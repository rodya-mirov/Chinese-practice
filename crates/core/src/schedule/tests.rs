use chrono::FixedOffset;

use super::*;
use Grade::{Again, Easy, Good, Hard};

/// Five hours behind UTC, so that days don't line up with it.
fn zone() -> FixedOffset {
    FixedOffset::west_opt(5 * 60 * 60).unwrap()
}

fn time(local: &str) -> DateTime<Utc> {
    format!("{local}:00-05:00").parse().unwrap()
}

fn scheduler(settings: ScheduleSettings) -> Scheduler<FixedOffset> {
    Scheduler::new(settings, zone())
}

fn schedule_at(reviews: &[(&str, Grade)], now: &str) -> Schedule {
    let reviews = reviews.iter().map(|&(at, grade)| (time(at), grade));
    scheduler(ScheduleSettings::default()).schedule(reviews, time(now))
}

fn schedule(reviews: &[(&str, Grade)]) -> Schedule {
    schedule_at(reviews, "2027-06-01T12:00")
}

/// The state, and the time until it is due in seconds.
fn after(reviews: &[(&str, Grade)]) -> (State, u32) {
    let schedule = schedule(reviews);
    (schedule.state, schedule.interval.unwrap())
}

const NOON: &str = "2027-01-01T12:00";

#[test]
fn a_word_without_reviews_is_new() {
    assert_eq!(schedule(&[]), Schedule::default());
    assert_eq!(schedule(&[]).state, State::New);
}

#[test]
fn again_leaves_a_word_up_for_review_and_any_other_grade_is_good_for_a_day() {
    let forgotten = schedule(&[(NOON, Again)]);
    assert_eq!(forgotten.state, State::Learning);
    assert_eq!(forgotten.due, Some(time(NOON)));
    assert_eq!(forgotten.last_review, Some(time(NOON)));
    assert_eq!(after(&[(NOON, Again), (NOON, Again)]), (State::Learning, 0));

    for grade in [Hard, Good, Easy] {
        // The same after "again" on the same day.
        for reviews in [&[(NOON, grade)][..], &[(NOON, Again), (NOON, grade)]] {
            let learned = schedule(reviews);
            assert_eq!(learned.state, State::Review);
            assert!(learned.due >= Some(time("2027-01-02T04:00")), "{grade:?}");
        }
    }
}

/// Such as one that was looked up in a story.
#[test]
fn a_word_can_be_reviewed_before_it_is_due() {
    let before = schedule(&[(NOON, Easy)]);
    assert_eq!(before.due, Some(time("2027-01-09T04:00")));
    for early in ["2027-01-01T18:00", "2027-01-04T12:00"] {
        let after = |grade| schedule(&[(NOON, Easy), (early, grade)]);
        let forgotten = after(Again);
        assert_eq!(forgotten.state, State::Relearning);
        assert_eq!(forgotten.due, Some(time(early)));
        assert!(forgotten.stability < before.stability);
        // Remembering it well doesn't bring it forward.
        for grade in [Good, Easy] {
            assert_eq!(after(grade).state, State::Review);
            assert!(after(grade).due >= before.due, "{early} {grade:?}");
        }
        assert!(after(Hard).due > Some(time(early)));
    }
}

#[test]
fn easy_waits_longest() {
    let (state, easy) = after(&[(NOON, Easy)]);
    assert_eq!(state, State::Review);
    let (_, good) = after(&[(NOON, Good)]);
    assert!(easy > good);
    // About a week, where newer versions of FSRS would wait much longer.
    assert_eq!(easy, 8 * DAY);
}

#[test]
fn a_forgotten_word_is_relearned() {
    let learned = [(NOON, Easy), ("2027-01-10T12:00", Good)];
    let before = schedule(&learned);
    assert_eq!(before.state, State::Review);

    let lapse = [&learned[..], &[("2027-03-10T12:00", Again)]].concat();
    let forgotten = schedule(&lapse);
    assert_eq!(forgotten.state, State::Relearning);
    assert_eq!(forgotten.due, Some(time("2027-03-10T12:00")));
    assert_eq!(forgotten.last_grade, Some(Again));
    assert!(forgotten.stability < before.stability);
    assert!(forgotten.difficulty > before.difficulty);

    let hard = [&lapse[..], &[("2027-03-10T12:30", Hard)]].concat();
    assert_eq!(schedule(&hard).state, State::Review);
    let again = [&lapse[..], &[("2027-03-10T12:30", Good)]].concat();
    let relearned = schedule(&again);
    assert_eq!(relearned.state, State::Review);
    assert!(relearned.interval < before.interval);
}

#[test]
fn a_second_review_on_the_same_day_counts_for_less() {
    let first = (NOON, Easy);
    let once = schedule(&[first]).stability.unwrap();
    let twice = schedule(&[first, ("2027-01-01T18:00", Good)])
        .stability
        .unwrap();
    let later = schedule(&[first, ("2027-01-09T12:00", Good)])
        .stability
        .unwrap();
    assert!(twice >= once, "{twice} after {once}");
    assert!(later > twice, "{later} after {twice}");
}

#[test]
fn nothing_waits_longer_than_the_maximum() {
    let mut reviews = Vec::new();
    let mut at = time(NOON);
    let scheduler = scheduler(ScheduleSettings::default());
    for _ in 0..8 {
        reviews.push((at, Easy));
        at = scheduler.schedule(reviews.clone(), at).due.unwrap();
    }
    let strong = scheduler.schedule(reviews, at);
    assert!(strong.stability.unwrap() > 180.0);
    assert_eq!(strong.interval, Some(180 * DAY));
    // It is still likely to be remembered, but it is due.
    assert!(strong.recall.unwrap() > 0.9);
    assert!(strong.due.unwrap() <= at);
}

#[test]
fn better_grades_wait_longer() {
    let learned = [(NOON, Easy), ("2027-01-09T12:00", Good)];
    let wait = |grade| after(&[&learned[..], &[("2027-02-09T12:00", grade)]].concat()).1;
    assert!(wait(Hard) < wait(Good));
    assert!(wait(Good) < wait(Easy));
}

#[test]
fn a_day_starts_at_four_in_the_morning() {
    // Both are the evening of the first, so the word is due on the ninth.
    let due = Some(time("2027-01-09T04:00"));
    assert_eq!(schedule(&[("2027-01-01T05:00", Easy)]).due, due);
    assert_eq!(schedule(&[("2027-01-02T03:59", Easy)]).due, due);
    let next = Some(time("2027-01-10T04:00"));
    assert_eq!(schedule(&[("2027-01-02T04:00", Easy)]).due, next);
}

#[test]
fn recall_fades() {
    let recall = |now| schedule_at(&[(NOON, Easy)], now).recall.unwrap();
    assert_eq!(recall("2027-01-01T13:00"), 1.0);
    assert!((0.88..0.92).contains(&recall("2027-01-09T12:00")));
    assert!(recall("2027-03-01T12:00") < 0.8);
    // The clock was set back.
    assert_eq!(recall("2026-12-01T12:00"), 1.0);
}

#[test]
fn settings_make_a_difference() {
    let with = |settings| {
        let schedule = scheduler(settings).schedule([(time(NOON), Good)], time(NOON));
        (schedule.state, schedule.interval.unwrap())
    };
    let default = ScheduleSettings::default;
    let (state, relaxed) = with(ScheduleSettings {
        recall: 0.8,
        ..default()
    });
    assert_eq!(state, State::Review);
    assert!(relaxed > with(default()).1);
    // Parameters that make no sense are left aside.
    let broken = ScheduleSettings {
        parameters: vec![1.0; 5],
        ..default()
    };
    assert_eq!(with(broken), with(default()));
}
