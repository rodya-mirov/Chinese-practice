use super::*;
use crate::Construction;

use std::collections::HashSet;

use crate::State;
use tempfile::TempDir;

pub(super) fn temporary() -> (TempDir, Vocabulary) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("not made yet").join("words.sqlite");
    (folder, Vocabulary::new(path))
}

pub(super) fn word(simplified: &str) -> Word {
    Word {
        simplified: simplified.into(),
        traditional: simplified.into(),
        pinyin: "pīnyīn".into(),
        meaning: "meaning".into(),
        ignored: false,
    }
}

pub(super) fn review(word: &str, at: &str) -> Review {
    Review {
        id: Uuid::new_v4(),
        card: CardId::word(word),
        at: at.parse().unwrap(),
        grade: Some(Grade::Good),
        kind: ReviewKind::Review,
        interval_before: Some(86_400),
        interval_after: Some(3 * 86_400),
        ease: Some(2.5),
        took_ms: Some(4_200),
    }
}

pub(super) fn event(word: &str, at: &str, kind: EventKind) -> WordEvent {
    WordEvent {
        id: Uuid::new_v4(),
        word: word.into(),
        at: at.parse().unwrap(),
        message: Some(Uuid::new_v4()),
        kind,
    }
}

#[test]
fn starts_empty_and_creates_the_file() {
    let (_folder, vocabulary) = temporary();
    vocabulary.prepare();
    assert!(vocabulary.path.exists());
    assert_eq!(vocabulary.words().unwrap(), []);
    assert_eq!(vocabulary.word("做").unwrap(), None);
}

#[test]
fn keeps_words_in_order_after_reopening() {
    let (_folder, vocabulary) = temporary();
    let ignored = Word {
        traditional: "愛".into(),
        ignored: true,
        ..word("爱")
    };
    let words = [word("做"), ignored, word("八")];
    assert_eq!(vocabulary.add_words(&words).unwrap(), 3);
    let again = Vocabulary::new(&vocabulary.path);
    assert_eq!(again.words().unwrap(), words);
    assert_eq!(again.word("爱").unwrap().as_ref(), Some(&words[1]));
}

#[test]
fn a_word_added_again_keeps_its_details() {
    let (_folder, vocabulary) = temporary();
    let words = [word("猫"), word("做")];
    vocabulary.add_words(&words).unwrap();
    let other = Word {
        meaning: "something else".into(),
        ..word("猫")
    };
    let more = [other, word("马")];
    assert_eq!(vocabulary.add_words(&more).unwrap(), 1);
    assert_eq!(vocabulary.add_words(&more).unwrap(), 0);
    assert_eq!(
        vocabulary.words().unwrap(),
        [word("猫"), word("做"), word("马")]
    );
}

#[test]
fn adds_all_of_the_words_or_none() {
    let (_folder, vocabulary) = temporary();
    assert!(vocabulary.add_words(&[word("做"), word("")]).is_err());
    assert_eq!(vocabulary.words().unwrap(), []);
}

#[test]
fn keeps_reviews_by_word_in_order_of_time() {
    let (_folder, vocabulary) = temporary();
    vocabulary.add_words(&[word("做"), word("八")]).unwrap();
    let later = review("做", "2026-12-27T10:00:00.250Z");
    let earlier = Review {
        grade: None,
        kind: ReviewKind::Manual,
        interval_before: None,
        interval_after: None,
        ease: None,
        took_ms: None,
        ..review("做", "2026-12-27T10:00:00Z")
    };
    for review in [&later, &earlier, &review("八", "2026-12-27T10:00:00Z")] {
        vocabulary.add_review(review).unwrap();
    }
    assert_eq!(
        vocabulary.reviews(&CardId::word("做")).unwrap(),
        [earlier, later]
    );
}

#[test]
fn every_grade_and_kind_comes_back() {
    let (_folder, vocabulary) = temporary();
    vocabulary.add_words(&[word("做")]).unwrap();
    let mut reviews = Vec::new();
    for (minute, (&grade, &kind)) in Grade::ALL.iter().zip(ReviewKind::ALL).enumerate() {
        reviews.push(Review {
            grade: Some(grade),
            kind,
            ..review("做", &format!("2026-12-27T10:0{minute}:00Z"))
        });
        vocabulary.add_review(&reviews[minute]).unwrap();
    }
    assert_eq!(reviews.len(), 4);
    assert_eq!(vocabulary.reviews(&CardId::word("做")).unwrap(), reviews);
}

#[test]
fn the_same_review_or_event_counts_once() {
    let (_folder, vocabulary) = temporary();
    vocabulary.add_words(&[word("做")]).unwrap();
    let review = review("做", "2026-12-27T10:00:00Z");
    let event = event("做", "2026-12-27T10:00:00Z", EventKind::Seen);
    for _ in 0..2 {
        vocabulary.add_review(&review).unwrap();
        vocabulary.add_event(&event).unwrap();
    }
    assert_eq!(vocabulary.reviews(&CardId::word("做")).unwrap(), [review]);
    assert_eq!(vocabulary.events("做").unwrap(), [event]);
}

#[test]
fn only_known_words_can_be_reviewed_but_any_word_has_events() {
    let (_folder, vocabulary) = temporary();
    let at = "2026-12-27T10:00:00Z";
    assert!(vocabulary.add_review(&review("瞅", at)).is_err());
    let events = [
        event("瞅", at, EventKind::Seen),
        event("瞅", "2026-12-27T10:01:00Z", EventKind::LookedUp),
        WordEvent {
            message: None,
            ..event("瞅", "2026-12-27T10:02:00Z", EventKind::Used)
        },
    ];
    for event in events.iter().rev() {
        vocabulary.add_event(event).unwrap();
    }
    assert_eq!(vocabulary.events("瞅").unwrap(), events);
}

#[test]
fn ignoring_changes_only_the_words_it_names_and_says_which() {
    let (_folder, vocabulary) = temporary();
    let named = |simplified: &str| Word {
        simplified: simplified.into(),
        ..Word::default()
    };
    let words = ["一", "二", "三"].map(named);
    vocabulary.add_words(&words).unwrap();
    let ignored = || -> Vec<_> {
        let words = vocabulary.words().unwrap().into_iter();
        words.filter(|w| w.ignored).map(|w| w.simplified).collect()
    };

    assert_eq!(
        vocabulary.set_ignored(&["二".into()], true).unwrap(),
        ["二"]
    );
    let all = ["一", "二", "四"].map(String::from);
    assert_eq!(vocabulary.set_ignored(&all, true).unwrap(), ["一"]);
    assert_eq!(ignored(), ["一", "二"]);

    assert_eq!(
        vocabulary.set_ignored(&["一".into()], false).unwrap(),
        ["一"]
    );
    assert_eq!(ignored(), ["二"]);
    assert_eq!(vocabulary.words().unwrap().len(), 3);
}

#[test]
fn lookups_are_told_apart_and_come_newest_first() {
    let (_folder, vocabulary) = temporary();
    let event = |kind, second| WordEvent {
        id: Uuid::new_v4(),
        word: "做".into(),
        at: DateTime::from_timestamp(second, 0).unwrap(),
        message: None,
        kind,
    };
    let events = [
        event(EventKind::LookedUp, 1),
        event(EventKind::Seen, 2),
        event(EventKind::LookedUp, 3),
    ];
    for event in &events {
        vocabulary.add_event(event).unwrap();
    }
    assert_eq!(
        vocabulary.lookups("做").unwrap(),
        [events[2].at, events[0].at]
    );
    assert!(vocabulary.lookups("一").unwrap().is_empty());
}

#[test]
fn logs_each_lookup_with_its_time_and_message() {
    let (_folder, vocabulary) = temporary();
    let message = Uuid::new_v4();
    let before = Utc::now();
    vocabulary.log_lookup("瞅".into(), Some(message));
    vocabulary.log_lookup("瞅".into(), None);
    let events = vocabulary.events("瞅").unwrap();
    assert_eq!(events.len(), 2);
    for event in &events {
        assert_eq!(event.kind, EventKind::LookedUp);
        assert!((before..=Utc::now()).contains(&event.at));
    }
    let mut messages: Vec<_> = events.iter().map(|event| event.message).collect();
    messages.sort();
    assert_eq!(messages, [None, Some(message)]);
}

#[test]
fn counts_the_lookups_of_some_messages() {
    let (_folder, vocabulary) = temporary();
    let [story, message, elsewhere] = [0; 3].map(|_| Uuid::new_v4());
    for place in [
        Some(story),
        Some(message),
        Some(message),
        Some(elsewhere),
        None,
    ] {
        vocabulary.log_lookup("瞅".into(), place);
    }
    vocabulary.log_lookup("做".into(), Some(elsewhere));
    vocabulary
        .add_event(&WordEvent {
            message: Some(story),
            ..event("做", "2026-12-26T10:00:00Z", EventKind::Seen)
        })
        .unwrap();
    let lookups = vocabulary.lookups_in(&[story, message]).unwrap();
    assert_eq!(lookups.into_iter().collect::<Vec<_>>(), [("瞅".into(), 3)]);
    assert!(vocabulary.lookups_in(&[]).unwrap().is_empty());
}

#[test]
fn a_lookup_that_cannot_be_logged_is_let_go() {
    let folder = tempfile::tempdir().unwrap();
    // A folder can't be opened as a file.
    Vocabulary::new(folder.path()).log_lookup("做".into(), None);
}

#[test]
fn leaves_a_newer_file_alone() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("words.sqlite");
    let db = Connection::open(&path).unwrap();
    db.pragma_update(None, "user_version", MIGRATIONS.len() as u32 + 1)
        .unwrap();
    drop(db);
    let before = std::fs::read(&path).unwrap();
    let vocabulary = Vocabulary::new(&path);
    vocabulary.prepare();
    let added = vocabulary.add_words(&[word("做")]);
    assert!(matches!(added, Err(VocabularyError::TooNew)));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn leaves_another_programs_file_alone() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("notes.sqlite");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE notes (text TEXT)").unwrap();
    drop(db);
    let before = std::fs::read(&path).unwrap();
    let vocabulary = Vocabulary::new(&path);
    vocabulary.prepare();
    let added = vocabulary.add_words(&[word("做")]);
    assert!(matches!(added, Err(VocabularyError::Foreign)));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn two_windows_can_create_it_at_once() {
    let (_folder, vocabulary) = temporary();
    std::thread::scope(|scope| {
        for name in ["一", "二", "三", "四", "五", "六", "七", "八"] {
            let vocabulary = &vocabulary;
            scope.spawn(move || vocabulary.add_words(&[word(name)]).unwrap());
        }
    });
    assert_eq!(vocabulary.words().unwrap().len(), 8);
}

fn graded(word: &str, at: &str, grade: Option<Grade>) -> Review {
    Review {
        grade,
        ..review(word, at)
    }
}

#[test]
fn a_word_is_up_for_review_when_it_is_new_or_due() {
    let (_folder, vocabulary) = temporary();
    let ignored = |name| Word {
        ignored: true,
        ..word(name)
    };
    let words = [
        word("新"),
        word("到"),
        word("等"),
        ignored("不"),
        ignored("没"),
    ];
    vocabulary.add_words(&words).unwrap();
    for (word, at) in [
        ("到", "2027-01-01T12:00:00Z"),
        ("没", "2027-01-01T12:00:00Z"),
        ("等", "2027-01-19T12:00:00Z"),
    ] {
        let review = graded(word, at, Some(Grade::Easy));
        vocabulary.add_review(&review).unwrap();
    }
    // Nothing was tested, so this one is still new.
    let manual = graded("新", "2027-01-19T12:00:00Z", None);
    vocabulary.add_review(&manual).unwrap();

    let now: DateTime<Utc> = "2027-01-20T12:00:00Z".parse().unwrap();
    let schedule = vocabulary.schedule(&now).unwrap();
    let found: Vec<_> = schedule
        .iter()
        .map(|w| (&*w.word.simplified, w.schedule.state, w.up))
        .collect();
    assert_eq!(
        found,
        [
            ("新", State::New, true),
            ("到", State::Review, true),
            ("等", State::Review, false),
            ("不", State::New, false),
            ("没", State::Review, false),
        ]
    );
}

#[test]
fn a_word_graded_again_stays_up_for_review() {
    let (_folder, vocabulary) = temporary();
    vocabulary.add_words(&[word("做")]).unwrap();
    // Added in the wrong order.
    for (at, grade) in [
        ("2027-01-20T12:00:00Z", Grade::Again),
        ("2027-01-01T12:00:00Z", Grade::Easy),
    ] {
        vocabulary
            .add_review(&graded("做", at, Some(grade)))
            .unwrap();
    }
    let up = |now: &str| {
        let now: DateTime<Utc> = now.parse().unwrap();
        vocabulary.schedule(&now).unwrap()[0].up
    };
    assert!(!up("2027-01-08T12:00:00Z"));
    assert!(up("2027-01-20T12:00:00Z"));
}

#[test]
fn an_older_file_gets_the_default_settings() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("words.sqlite");
    let db = database::open(&path, &MIGRATIONS[..1], None).unwrap();
    db.execute(
        "INSERT INTO words (simplified, traditional, pinyin, meaning) VALUES ('做', '', '', '')",
        [],
    )
    .unwrap();
    drop(db);

    let vocabulary = Vocabulary::new(&path);
    assert_eq!(vocabulary.schedule(&Utc::now()).unwrap().len(), 1);
    let db = vocabulary.open().unwrap();
    assert_eq!(read_settings(&db).unwrap(), ScheduleSettings::default());
}

#[test]
fn settings_are_read_from_the_file() {
    let (_folder, vocabulary) = temporary();
    let db = vocabulary.open().unwrap();
    db.execute_batch(
        "UPDATE settings SET value = '0.85' WHERE name = 'recall';
         UPDATE settings SET value = '25' WHERE name = 'day_start';
         UPDATE settings SET value = 'soon' WHERE name = 'maximum_interval';
         DELETE FROM settings WHERE name = 'parameters';",
    )
    .unwrap();
    let expected = ScheduleSettings {
        recall: 0.85,
        ..ScheduleSettings::default()
    };
    assert_eq!(read_settings(&db).unwrap(), expected);
}

#[test]
fn stays_quick_with_thousands_of_words() {
    let (_folder, vocabulary) = temporary();
    let words: Vec<_> = (0..5_000).map(|n| word(&n.to_string())).collect();
    vocabulary.add_words(&words).unwrap();
    let mut db = vocabulary.open().unwrap();
    let update = db.transaction().unwrap();
    for n in 0..50_000 {
        update
            .execute(
                "INSERT INTO reviews (id, word, at, grade, kind) VALUES (?1, ?2, ?3, 3, 'review')",
                params![
                    n.to_string(),
                    (n % 5_000).to_string(),
                    DateTime::from_timestamp(1_700_000_000 + i64::from(n) * 600, 0)
                ],
            )
            .unwrap();
    }
    update.commit().unwrap();
    let start = std::time::Instant::now();
    assert_eq!(vocabulary.schedule(&Utc::now()).unwrap().len(), 5_000);
    // Tests aren't optimized, and CI is slow. The app takes a small part of this.
    let took = start.elapsed();
    println!("{took:?}");
    assert!(took < std::time::Duration::from_secs(5), "{took:?}");
}

#[test]
fn due_and_new_words_are_counted_separately() {
    let (_folder, vocabulary) = temporary();
    let count = |now: &str| {
        let now: DateTime<Utc> = now.parse().unwrap();
        let up = vocabulary.up_for_review(&now).unwrap();
        (up.due, up.new)
    };
    assert_eq!(count("2027-01-01T12:00:00Z"), (0, 0));

    let words = ["一", "二", "三"].map(word);
    vocabulary.add_words(&words).unwrap();
    let review = graded("一", "2027-01-01T12:00:00Z", Some(Grade::Easy));
    vocabulary.add_review(&review).unwrap();
    assert_eq!(count("2027-01-01T12:01:00Z"), (0, 2));
    // A new day starts at four.
    assert_eq!(count("2027-01-09T03:59:00Z"), (0, 2));
    assert_eq!(count("2027-01-09T04:00:00Z"), (1, 2));

    let ignored = ["一", "二"].map(String::from);
    vocabulary.set_ignored(&ignored, true).unwrap();
    assert_eq!(count("2027-01-09T04:00:00Z"), (0, 1));
}

#[test]
fn a_word_that_is_found_says_when_it_is_due() {
    let (_folder, vocabulary) = temporary();
    vocabulary.add_words(&["一", "二"].map(word)).unwrap();
    let review = graded("二", "2027-01-01T12:00:00Z", Some(Grade::Easy));
    vocabulary.add_review(&review).unwrap();
    let now: DateTime<Utc> = "2027-01-01T12:00:00Z".parse().unwrap();
    let found = vocabulary.search("二", None, None, &now).unwrap();
    assert_eq!(found.len(), 1);
    // As the interface gets it.
    let json = serde_json::to_value(&found[0]).unwrap();
    assert_eq!(json["simplified"], "二");
    assert_eq!(json["state"], "review");
    assert_eq!(json["due"], "2027-01-09T04:00:00Z");
}

#[test]
fn words_are_sorted_by_when_they_are_next_up_for_review() {
    let (_folder, vocabulary) = temporary();
    let words = ["远", "略", "新", "久", "近", "又新", "又略"].map(word);
    vocabulary.add_words(&words).unwrap();
    for (word, at) in [
        ("远", "2027-02-27T12:00:00Z"),
        ("略", "2027-01-01T12:00:00Z"),
        ("久", "2027-01-02T12:00:00Z"),
        ("近", "2027-02-01T12:00:00Z"),
    ] {
        let review = graded(word, at, Some(Grade::Easy));
        vocabulary.add_review(&review).unwrap();
    }
    let ignored = ["略", "又略"].map(String::from);
    vocabulary.set_ignored(&ignored, true).unwrap();

    let now: DateTime<Utc> = "2027-03-01T12:00:00Z".parse().unwrap();
    let sorted = |query: &str, order| -> Vec<String> {
        let found = vocabulary.search(query, None, order, &now).unwrap();
        found.into_iter().map(|word| word.word.simplified).collect()
    };
    let soonest = Some(ReviewOrder::Soonest);
    let latest = Some(ReviewOrder::Latest);
    assert_eq!(
        sorted("", None),
        ["远", "略", "新", "久", "近", "又新", "又略"]
    );
    assert_eq!(
        sorted("", soonest),
        ["新", "又新", "久", "近", "远", "略", "又略"]
    );
    assert_eq!(
        sorted("", latest),
        ["远", "近", "久", "新", "又新", "略", "又略"]
    );
    // The exact match is still first among those that are new.
    assert_eq!(sorted("新", soonest), ["新", "又新"]);
    assert_eq!(sorted("略", latest), ["略", "又略"]);
}

#[test]
fn words_are_counted_by_when_they_are_next_up_for_review() {
    let (_folder, vocabulary) = temporary();
    let words = ["新", "忘", "早", "近", "也近", "远", "略", "新略"].map(word);
    vocabulary.add_words(&words).unwrap();
    // An easy word is due eight days later.
    for (word, at, grade) in [
        ("忘", "2027-01-20T12:00:00Z", Grade::Again),
        ("早", "2027-01-01T12:00:00Z", Grade::Easy),
        ("近", "2027-01-13T12:00:00Z", Grade::Easy),
        ("也近", "2027-01-19T12:00:00Z", Grade::Easy),
        ("远", "2027-01-20T12:00:00Z", Grade::Easy),
        ("略", "2027-01-13T12:00:00Z", Grade::Easy),
    ] {
        vocabulary
            .add_review(&graded(word, at, Some(grade)))
            .unwrap();
    }
    let ignored = ["略", "新略"].map(String::from);
    vocabulary.set_ignored(&ignored, true).unwrap();

    let time = |now: &str| -> DateTime<Utc> { now.parse().unwrap() };
    let found = |group, now: &str| -> Vec<String> {
        let found = vocabulary.search("", Some(group), None, &time(now));
        let found = found.unwrap().into_iter();
        found.map(|word| word.word.simplified).collect()
    };
    let date = |day| NaiveDate::from_ymd_opt(2027, 1, day).unwrap();

    let now = "2027-01-20T13:00:00Z";
    assert_eq!(found(Group::New, now), ["新"]);
    assert_eq!(found(Group::Due, now), ["忘", "早"]);
    // The seventh day still counts, and the eighth doesn't.
    assert_eq!(found(Group::Week, now), ["近", "也近"]);
    assert_eq!(found(Group::Later, now), ["远"]);
    assert_eq!(found(Group::Day(date(21)), now), ["近"]);
    assert_eq!(found(Group::Day(date(28)), now), ["远"]);
    // It is due, so it isn't coming up.
    assert!(found(Group::Day(date(9)), now).is_empty());

    let outlook = vocabulary.outlook(&time(now)).unwrap();
    let counts = |outlook: &Outlook| (outlook.new, outlook.due, outlook.week, outlook.later);
    assert_eq!(counts(&outlook), (1, 2, 2, 1));
    let up = vocabulary.up_for_review(&time(now)).unwrap();
    assert_eq!((up.new, up.due), (outlook.new, outlook.due));
    let days: Vec<_> = outlook.days.iter().map(|day| day.date).collect();
    assert_eq!(days.len(), 14);
    assert_eq!(
        (days[0], days[13]),
        (date(21), date(31) + chrono::Days::new(3))
    );
    for day in &outlook.days {
        let expected = match day.date {
            day if [date(21), date(27), date(28)].contains(&day) => 1,
            _ => 0,
        };
        assert_eq!(day.words, expected, "{}", day.date);
    }

    // The small hours still belong to the day before.
    let night = vocabulary.outlook(&time("2027-01-21T03:59:00Z")).unwrap();
    assert_eq!(night, outlook);
    let morning = vocabulary.outlook(&time("2027-01-21T04:00:00Z")).unwrap();
    assert_eq!(counts(&morning), (1, 3, 2, 0));
    assert_eq!(morning.days[0].date, date(22));
}

#[test]
fn a_group_is_read_as_the_interface_sends_it() {
    let read = |json: &str| serde_json::from_str::<Group>(json).unwrap();
    assert_eq!(read(r#""week""#), Group::Week);
    let date = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
    assert_eq!(read(r#"{"day":"2027-01-05"}"#), Group::Day(date));
}

#[test]
fn a_group_can_be_searched() {
    let (_folder, vocabulary) = temporary();
    vocabulary.add_words(&["一", "一二"].map(word)).unwrap();
    let review = graded("一", "2027-01-01T12:00:00Z", Some(Grade::Easy));
    vocabulary.add_review(&review).unwrap();
    let now: DateTime<Utc> = "2027-01-01T13:00:00Z".parse().unwrap();
    let found = vocabulary.search("一", Some(Group::New), None, &now);
    let found = found.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].word.simplified, "一二");
}

#[test]
fn a_story_practises_the_most_urgent_words_first() {
    let (_folder, vocabulary) = temporary();
    let mut words = ["新", "又新", "等", "早", "忘", "久"].map(word);
    vocabulary.add_words(&words).unwrap();
    words[0].simplified = "不".into();
    words[0].ignored = true;
    vocabulary.add_words(&words[..1]).unwrap();
    for (word, at, grade) in [
        // Both due, and the second one for much longer.
        ("早", "2027-02-20T12:00:00Z", Grade::Easy),
        ("久", "2027-01-01T12:00:00Z", Grade::Easy),
        ("忘", "2027-03-01T11:00:00Z", Grade::Again),
        ("等", "2027-03-01T11:00:00Z", Grade::Easy),
    ] {
        vocabulary
            .add_review(&graded(word, at, Some(grade)))
            .unwrap();
    }
    let now: DateTime<Utc> = "2027-03-01T12:00:00Z".parse().unwrap();
    assert_eq!(
        vocabulary.for_story(10, &now),
        // 等 isn't up for review, so it only fills up the rest.
        ["忘", "久", "早", "新", "又新", "等"]
    );
    assert_eq!(vocabulary.for_story(2, &now), ["忘", "久"]);
    assert!(vocabulary.for_story(0, &now).is_empty());
}

#[test]
fn a_story_is_filled_up_with_random_words() {
    let (_folder, vocabulary) = temporary();
    let names: Vec<_> = (0..20).map(|n| n.to_string()).collect();
    let words: Vec<_> = names.iter().map(|name| word(name)).collect();
    vocabulary.add_words(&words).unwrap();
    for name in &names {
        let review = graded(name, "2027-01-01T12:00:00Z", Some(Grade::Easy));
        vocabulary.add_review(&review).unwrap();
    }
    vocabulary.add_words(&[word("新")]).unwrap();
    vocabulary.set_ignored(&names[..5], true).unwrap();
    let now: DateTime<Utc> = "2027-01-01T13:00:00Z".parse().unwrap();
    let mut picked = HashSet::new();
    for _ in 0..200 {
        let words = vocabulary.for_story(5, &now);
        assert_eq!(words[0], "新");
        let distinct: HashSet<_> = words.iter().cloned().collect();
        assert_eq!(distinct.len(), 5);
        picked.extend(distinct);
    }
    // Every word gets its turn, except those that are ignored.
    assert_eq!(picked.len(), 16);
    assert!(names[..5].iter().all(|name| !picked.contains(name)));
}

#[test]
fn a_story_never_gets_more_than_the_most_words() {
    let (_folder, vocabulary) = temporary();
    let words: Vec<_> = (0..30).map(|n| word(&n.to_string())).collect();
    vocabulary.add_words(&words).unwrap();
    assert_eq!(vocabulary.for_story(99, &Utc::now()).len(), 10);
}

#[test]
fn a_story_has_no_words_if_the_vocabulary_cannot_be_read() {
    let folder = tempfile::tempdir().unwrap();
    // A folder can't be opened as a file.
    assert!(
        Vocabulary::new(folder.path())
            .for_story(5, &Utc::now())
            .is_empty()
    );
}

#[test]
fn grading_a_word_records_what_it_did() {
    let (_folder, vocabulary) = temporary();
    vocabulary.add_words(&[word("做")]).unwrap();
    for (at, grade) in [
        ("2027-01-01T12:00:00Z", Grade::Again),
        ("2027-01-01T12:20:00Z", Grade::Easy),
        ("2027-03-01T12:00:00Z", Grade::Again),
        ("2027-03-01T12:20:00Z", Grade::Good),
    ] {
        let at: DateTime<Utc> = at.parse().unwrap();
        vocabulary
            .grade(&CardId::word("做"), grade, 90_000, &at)
            .unwrap();
    }
    let reviews = vocabulary.reviews(&CardId::word("做")).unwrap();
    let kinds: Vec<_> = reviews.iter().map(|review| review.kind).collect();
    use ReviewKind::{Learning, Relearning};
    assert_eq!(kinds, [Learning, Learning, ReviewKind::Review, Relearning]);
    assert_eq!(reviews[0].interval_before, None);
    assert_eq!(reviews[0].interval_after, Some(0));
    for pair in reviews.windows(2) {
        assert_eq!(pair[0].interval_after, pair[1].interval_before);
    }
    assert_eq!(reviews[0].took_ms, Some(60_000));
}

#[test]
fn an_undone_review_stays_in_the_log_but_counts_for_nothing() {
    let (_folder, vocabulary) = temporary();
    vocabulary.add_words(&[word("猫"), word("狗")]).unwrap();
    let time = |at: &str| at.parse::<DateTime<Utc>>().unwrap();
    let first = time("2027-01-01T12:00:00Z");
    vocabulary
        .grade(&CardId::word("猫"), Grade::Good, 0, &first)
        .unwrap();
    let now = time("2027-01-20T12:00:00Z");
    let practice = SavedPractice {
        started: now,
        cards: vec!["猫".into(), "狗".into()],
        ..SavedPractice::default()
    };
    let state = || {
        let schedule = vocabulary.schedule(&now).unwrap();
        let reviews = vocabulary.reviews(&CardId::word("猫")).unwrap();
        (
            schedule,
            reviews,
            vocabulary.drill(&practice, &now).unwrap(),
        )
    };
    let steps = [
        ("猫", Grade::Again),
        ("狗", Grade::Good),
        ("猫", Grade::Good),
    ];
    for (minute, (word, grade)) in (1..).zip(steps) {
        let before = state();
        // The card that is graded is always the first one.
        assert_eq!(before.2.left[0], CardId::word(word));
        let at = now + chrono::TimeDelta::minutes(minute);
        let review = vocabulary
            .grade(&CardId::word(word), grade, 0, &at)
            .unwrap();
        assert_ne!(state(), before);
        vocabulary.undo(review).unwrap();
        assert_eq!(state(), before);
        // Undoing it again changes nothing.
        vocabulary.undo(review).unwrap();
        vocabulary
            .grade(&CardId::word(word), grade, 0, &at)
            .unwrap();
    }
    let drill = vocabulary.drill(&practice, &now).unwrap();
    assert_eq!((drill.left, drill.done), (vec![CardId::word("狗")], 1));
    // One from before, and three that were given twice.
    let (_, rows) = database::samples::table(&vocabulary.path, "reviews");
    assert_eq!(rows.len(), 7);
}

#[test]
fn only_saved_words_can_be_graded() {
    let (_folder, vocabulary) = temporary();
    let graded = vocabulary.grade(&CardId::word("瞅"), Grade::Good, 1_000, &Utc::now());
    assert!(graded.is_err());
}

// The samples are never changed. See `saved/README.md`.
const SAMPLES: [&str; 6] = [
    include_str!("../../saved/vocabulary/sample-1.sql"),
    include_str!("../../saved/vocabulary/sample-2.sql"),
    include_str!("../../saved/vocabulary/sample-3.sql"),
    include_str!("../../saved/vocabulary/sample-4.sql"),
    include_str!("../../saved/vocabulary/sample-5.sql"),
    include_str!("../../saved/vocabulary/sample-6.sql"),
];

fn sample_id(number: u128) -> Uuid {
    Uuid::from_u128(0x00000000_0000_4000_8000_000000000000 + number)
}

fn sample_words() -> [Word; 2] {
    let word = |simplified: &str, traditional: &str, pinyin: &str, meaning: &str, ignored| Word {
        simplified: simplified.into(),
        traditional: traditional.into(),
        pinyin: pinyin.into(),
        meaning: meaning.into(),
        ignored,
    };
    [
        word("长", "長", "cháng / zhǎng", "long; to grow (zhǎng)", false),
        word("猫", "貓", "māo", "cat", true),
    ]
}

fn sample_reviews() -> Vec<Review> {
    use Grade::*;
    use ReviewKind::{Learning, Manual, Relearning};
    let rows = [
        (
            "10:00:00",
            Some(Again),
            Learning,
            None,
            Some(60),
            None,
            Some(1500),
        ),
        (
            "11:00:00",
            Some(Hard),
            ReviewKind::Review,
            Some(60),
            Some(86_400),
            Some(2.5),
            Some(2500),
        ),
        (
            "12:00:00.250",
            Some(Good),
            Relearning,
            Some(86_400),
            Some(172_800),
            None,
            None,
        ),
        ("13:00:00", Some(Easy), Learning, None, None, None, None),
        ("14:00:00", None, Manual, None, None, None, None),
    ];
    let reviews = (1..).zip(rows).map(|(number, row)| {
        let (time, grade, kind, interval_before, interval_after, ease, took_ms) = row;
        Review {
            id: sample_id(number),
            card: CardId::word("长"),
            at: format!("2026-12-26T{time}Z").parse().unwrap(),
            grade,
            kind,
            interval_before,
            interval_after,
            ease,
            took_ms,
        }
    });
    reviews.collect()
}

/// Only since the third format, and it is never among a word's reviews.
fn sample_undone() -> (Review, DateTime<Utc>) {
    let review = Review {
        id: sample_id(0x10),
        card: CardId::word("长"),
        at: "2026-12-26T15:00:00Z".parse().unwrap(),
        grade: Some(Grade::Again),
        kind: ReviewKind::Review,
        interval_before: Some(172_800),
        interval_after: Some(0),
        ease: None,
        took_ms: Some(3500),
    };
    (review, "2026-12-26T15:00:05Z".parse().unwrap())
}

/// The same reviews of a construction, and the one that was undone. Only since the fifth format.
fn sample_construction_reviews() -> (Vec<Review>, Review) {
    let of_construction = |review: Review| Review {
        id: Uuid::from_u128(review.id.as_u128() + 0x100),
        card: CardId::Construction("yibian-yibian".into()),
        ..review
    };
    let reviews = sample_reviews().into_iter().map(of_construction);
    (reviews.collect(), of_construction(sample_undone().0))
}

fn sample_events() -> [WordEvent; 3] {
    let event = |number, time: &str, message: Option<u128>, kind| WordEvent {
        id: sample_id(number),
        word: "囧".into(),
        at: format!("2026-12-26T{time}Z").parse().unwrap(),
        message: message.map(sample_id),
        kind,
    };
    [
        event(6, "10:00:00", Some(9), EventKind::Seen),
        event(7, "11:00:00", Some(9), EventKind::Used),
        event(8, "12:00:00", None, EventKind::LookedUp),
    ]
}

#[test]
fn reads_every_format() {
    assert_eq!(
        SAMPLES.len(),
        MIGRATIONS.len(),
        "a migration needs a sample"
    );
    for (number, sample) in (1..).zip(SAMPLES) {
        let (_folder, vocabulary) = temporary();
        database::samples::create(&vocabulary.path, MIGRATIONS, number, sample);
        assert_eq!(vocabulary.words().unwrap(), sample_words());
        assert_eq!(
            vocabulary.reviews(&CardId::word("长")).unwrap(),
            sample_reviews()
        );
        assert_eq!(vocabulary.events("囧").unwrap(), sample_events());
        let settings = read_settings(&vocabulary.open().unwrap()).unwrap();
        let expected = match number {
            1 => ScheduleSettings::default(),
            _ => ScheduleSettings {
                recall: 0.8,
                day_start: 5,
                maximum_interval: 90,
                parameters: vec![0.5, 1.5],
            },
        };
        assert_eq!(settings, expected);
        // All of them are practised, whatever was chosen before. Only the sixth format has ignored
        // ones, and one that isn't in the app's list.
        let constructions = vocabulary.constructions(&Utc::now()).unwrap();
        let mut expected = Construction::all().to_vec();
        let mut ignored = Vec::new();
        if number >= 6 {
            expected.push(constructions::tests::own());
            ignored = vec!["mine", "yibian-yibian"];
        }
        assert_eq!(constructions.len(), expected.len());
        for listed in &constructions {
            assert!(expected.contains(&listed.construction));
            let id = &*listed.construction.id;
            assert_eq!(listed.ignored, ignored.contains(&id), "{id}");
        }
        let reviews = vocabulary.reviews(&CardId::Construction("yibian-yibian".into()));
        let (expected, _) = sample_construction_reviews();
        let expected = if number < 5 { Vec::new() } else { expected };
        assert_eq!(reviews.unwrap(), expected);
    }
}

#[test]
fn writes_the_newest_format() {
    let (_folder, sample) = temporary();
    let newest = SAMPLES.last().unwrap();
    database::samples::create(&sample.path, MIGRATIONS, MIGRATIONS.len(), newest);
    let (_folder, written) = temporary();
    written.add_words(&sample_words()).unwrap();
    for review in sample_reviews() {
        written.add_review(&review).unwrap();
    }
    let (undone, at) = sample_undone();
    written.add_review(&undone).unwrap();
    written.add_undone(undone.id, at).unwrap();
    let (reviews, undone) = sample_construction_reviews();
    for review in reviews.iter().chain([&undone]) {
        written.add_review(review).unwrap();
    }
    written.add_undone(undone.id, at).unwrap();
    for event in sample_events() {
        written.add_event(&event).unwrap();
    }
    constructions::tests::add_own(&written, &constructions::tests::own());
    written
        .ignore_constructions(&["mine".into()], true)
        .unwrap();
    for table in [
        "words",
        "reviews",
        "undone_reviews",
        "word_events",
        "construction_reviews",
    ] {
        let read = |vocabulary: &Vocabulary| database::samples::table(&vocabulary.path, table);
        assert_eq!(read(&written), read(&sample));
    }
    // The built-in ones change with the app's list, so only the other is compared, without the
    // number of its row.
    let own = |vocabulary: &Vocabulary| {
        let (columns, rows) = database::samples::table(&vocabulary.path, "constructions");
        let id = rusqlite::types::Value::from("mine".to_string());
        let row = rows.into_iter().find(|row| row[1] == id).unwrap();
        (columns, row[1..].to_vec())
    };
    assert_eq!(own(&written), own(&sample));
}

#[test]
fn every_stored_name_is_in_the_sample() {
    let (reviews, events) = (sample_reviews(), sample_events());
    for &grade in Grade::ALL {
        assert!(reviews.iter().any(|r| r.grade == Some(grade)), "{grade:?}");
    }
    for &kind in ReviewKind::ALL {
        assert!(reviews.iter().any(|r| r.kind == kind), "{kind:?}");
    }
    for &kind in EventKind::ALL {
        assert!(events.iter().any(|e| e.kind == kind), "{kind:?}");
    }
}
