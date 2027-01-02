//! The queue of flashcards after a story. Everything is worked out from the log of reviews, so it
//! goes on where it was after an interruption, and a review that is undone leaves no trace.

use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use crate::{Grade, Scheduler};

/// What a flashcard is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardId {
    /// The simplified form of a word in the vocabulary.
    Word(String),
    /// The id of a construction.
    Construction(String),
}

#[cfg(test)]
impl CardId {
    pub(crate) fn word(word: &str) -> Self {
        Self::Word(word.into())
    }
}

/// How far a drill has come.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Drill {
    /// The cards that aren't finished, in the order in which they come next.
    pub left: Vec<CardId>,
    /// How many cards are finished.
    pub done: usize,
    /// How many of those that are left have been graded, and only need one more "good".
    pub halfway: usize,
    /// What each grade would do to the first card that is left.
    pub outcomes: Option<Outcomes>,
}

/// In how many days a word would be due after each grade. `None` if it would come back in the same
/// drill instead.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Outcomes {
    pub again: Option<u32>,
    pub hard: Option<u32>,
    pub good: Option<u32>,
    pub easy: Option<u32>,
}

/// A card with its graded reviews, oldest first.
pub(crate) struct Drilled {
    pub card: CardId,
    /// It isn't shown any more, unless it was finished before.
    pub ignored: bool,
    pub reviews: Vec<(DateTime<Utc>, Grade)>,
}

impl Drill {
    /// Takes the cards in their order. Those that weren't graded since the drill
    /// started come first. One that was graded without being finished went to the back.
    pub(crate) fn new<Tz: TimeZone>(
        started: DateTime<Utc>,
        cards: Vec<Drilled>,
        scheduler: &Scheduler<Tz>,
        now: DateTime<Utc>,
    ) -> Self {
        let mut done = 0;
        let mut halfway = 0;
        let mut left = Vec::new();
        for Drilled {
            card,
            ignored,
            reviews,
        } in cards
        {
            let goods = goods_left(started, &reviews);
            if goods == 0 {
                done += 1;
            } else if !ignored {
                let last = reviews.last().filter(|(at, _)| *at >= started).copied();
                halfway += usize::from(last.is_some() && goods == 1);
                left.push((last.map(|(at, _)| at), card, reviews));
            }
        }
        left.sort_by_key(|(last, ..)| *last);
        let outcomes = left.first().map(|(_, _, reviews)| {
            let after = |grade| {
                let mut reviews = reviews.clone();
                reviews.push((now, grade));
                let finished = goods_left(started, &reviews) == 0;
                finished.then(|| scheduler.schedule(reviews, now).days())?
            };
            Outcomes {
                again: after(Grade::Again),
                hard: after(Grade::Hard),
                good: after(Grade::Good),
                easy: after(Grade::Easy),
            }
        });
        Self {
            left: left.into_iter().map(|(_, card, _)| card).collect(),
            done,
            halfway,
            outcomes,
        }
    }
}

/// How many more times a word has to be graded "good" to be finished, much as with Anki's learning
/// steps: twice for one that had never been graded "good" or "easy" before the drill, and once for
/// one that was missed. "Hard" changes nothing about that, so the word keeps coming back, and
/// "easy" finishes it at once. "Again" starts over. A known word that isn't missed is finished by
/// any other grade.
fn goods_left(started: DateTime<Utc>, reviews: &[(DateTime<Utc>, Grade)]) -> u8 {
    let (before, since) = reviews.split_at(reviews.partition_point(|(at, _)| *at < started));
    let learned = |(_, grade): &(DateTime<Utc>, Grade)| matches!(grade, Grade::Good | Grade::Easy);
    let mut known = before.iter().any(learned);
    // Whether it has to be learned, for the first time or again. If not, it only has to be tested.
    // "Hard" after a miss didn't get it back.
    let mut latest = before
        .iter()
        .rev()
        .filter(|(_, grade)| *grade != Grade::Hard);
    let mut learning = !latest.next().is_some_and(learned);
    let steps = |known| -> u8 { if known { 1 } else { 2 } };
    let mut left = steps(known);
    for (_, grade) in since {
        left = match grade {
            Grade::Again => {
                learning = true;
                steps(known)
            }
            Grade::Hard if learning => left,
            Grade::Good if learning => left.saturating_sub(1),
            _ => 0,
        };
        if left == 0 {
            (known, learning) = (true, false);
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScheduleSettings;
    use Grade::*;
    use chrono::TimeDelta;

    const START: DateTime<Utc> = DateTime::UNIX_EPOCH;

    /// With the minute of each review. Those before the start are negative.
    fn drilled(word: &str, reviews: &[(i64, Grade)]) -> Drilled {
        let at = |minute| START + TimeDelta::minutes(minute);
        Drilled {
            card: CardId::word(word),
            ignored: false,
            reviews: reviews.iter().map(|&(m, grade)| (at(m), grade)).collect(),
        }
    }

    fn drill(words: Vec<Drilled>) -> Drill {
        let scheduler = Scheduler::new(ScheduleSettings::default(), Utc);
        Drill::new(START, words, &scheduler, START + TimeDelta::hours(1))
    }

    fn finished(reviews: &[(i64, Grade)]) -> bool {
        drill(vec![drilled("猫", reviews)]).done == 1
    }

    #[test]
    fn a_known_word_is_finished_by_any_grade_but_again() {
        assert!(!finished(&[(-5, Good)]));
        for grade in [Hard, Good, Easy] {
            assert!(finished(&[(-5, Good), (1, grade)]));
        }
    }

    #[test]
    fn a_missed_word_needs_one_good_and_hard_repeats_it() {
        assert!(!finished(&[(-5, Good), (1, Again)]));
        assert!(!finished(&[(-5, Good), (1, Again), (2, Hard), (3, Hard)]));
        assert!(finished(&[(-5, Good), (1, Again), (2, Hard), (3, Good)]));
        assert!(finished(&[(-5, Good), (1, Again), (2, Easy)]));
        // Also if it was missed in an earlier practice, and not learned again there.
        assert!(!finished(&[(-9, Good), (-5, Again), (1, Hard)]));
        assert!(finished(&[(-9, Good), (-5, Again), (1, Good)]));
        assert!(!finished(&[(-9, Good), (-5, Again), (-4, Hard), (1, Hard)]));
        assert!(finished(&[(-9, Good), (-5, Again), (-4, Good), (1, Hard)]));
        // It was finished and then missed, such as in another chat.
        assert!(!finished(&[(-5, Good), (1, Good), (2, Again)]));
    }

    #[test]
    fn a_new_word_needs_two_goods_or_one_easy() {
        assert!(!finished(&[]));
        assert!(!finished(&[(1, Good)]));
        assert!(!finished(&[(1, Hard), (2, Hard), (3, Hard), (4, Hard)]));
        assert!(finished(&[(1, Good), (2, Good)]));
        // "Hard" neither counts nor starts over, but "again" does.
        assert!(finished(&[(1, Hard), (2, Good), (3, Hard), (4, Good)]));
        assert!(!finished(&[(1, Good), (2, Again), (3, Good)]));
        assert!(finished(&[(1, Good), (2, Again), (3, Good), (4, Good)]));
        assert!(finished(&[(1, Easy)]));
        assert!(finished(&[(1, Again), (2, Easy)]));
        // One that was only ever missed isn't known either.
        assert!(!finished(&[(-5, Again), (1, Good)]));
        assert!(!finished(&[(-5, Again), (-4, Hard), (1, Hard), (2, Good)]));
    }

    #[test]
    fn unfinished_words_go_to_the_back() {
        let words = vec![
            drilled("一", &[(-9, Good), (3, Again)]),
            drilled("二", &[(1, Good)]),
            drilled("三", &[(-9, Good), (2, Good)]),
            drilled("四", &[]),
            // A review from before the start doesn't move it.
            drilled("五", &[(-1, Good)]),
        ];
        let drill = drill(words);
        let left = ["四", "五", "二", "一"].map(CardId::word);
        assert_eq!(drill.left, left);
        // Both that were graded only need one more "good", unlike 四 and 五.
        assert_eq!((drill.done, drill.halfway), (1, 2));
    }

    #[test]
    fn each_grade_says_what_it_would_do_to_the_next_word() {
        let outcomes = |reviews| drill(vec![drilled("猫", reviews)]).outcomes;
        let days = |hard, good, easy| {
            Some(Outcomes {
                again: None,
                hard,
                good,
                easy,
            })
        };
        // Only "easy" finishes a new word at once.
        assert_eq!(outcomes(&[]), days(None, None, Some(8)));
        assert_eq!(outcomes(&[(1, Again)]).unwrap().good, None);
        let second = outcomes(&[(1, Good)]).unwrap();
        assert_eq!(second.again, None);
        assert_eq!(second.hard, None);
        assert!(second.good.unwrap() >= 1 && second.easy > second.good);
        // A known one is finished by any other grade.
        let known = outcomes(&[(-20 * 24 * 60, Good)]).unwrap();
        assert!(known.again.is_none() && known.hard.is_some() && known.good > known.hard);
        let missed = outcomes(&[(-20 * 24 * 60, Good), (1, Again)]).unwrap();
        assert!(missed.hard.is_none() && missed.good.is_some());
        // Nothing is left.
        assert_eq!(outcomes(&[(1, Easy)]), None);
    }

    #[test]
    fn an_ignored_word_only_counts_if_it_was_finished() {
        let ignored = |word, reviews| Drilled {
            ignored: true,
            ..drilled(word, reviews)
        };
        let words = vec![ignored("一", &[(1, Easy)]), ignored("二", &[(2, Again)])];
        let drill = drill(words);
        assert_eq!((drill.left.len(), drill.done), (0, 1));
    }
}
