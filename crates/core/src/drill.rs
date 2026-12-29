//! The queue of flashcards after a story. Everything is worked out from the log of reviews, so it
//! goes on where it was after an interruption, and a review that is undone leaves no trace.

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::Grade;

/// How far a drill has come.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Drill {
    /// The words that aren't finished, in the order in which they come next.
    pub left: Vec<String>,
    /// How many words are finished.
    pub done: usize,
}

/// A word on one of the cards, with its graded reviews, oldest first.
pub(crate) struct Drilled {
    pub word: String,
    /// It has no card any more, unless it was finished before.
    pub ignored: bool,
    pub reviews: Vec<(DateTime<Utc>, Grade)>,
}

impl Drill {
    /// Takes the words in the order of their cards. Those that weren't graded since the drill
    /// started come first. One that was graded without being finished went to the back.
    pub(crate) fn new(started: DateTime<Utc>, words: Vec<Drilled>) -> Self {
        let mut done = 0;
        let mut left = Vec::new();
        for Drilled {
            word,
            ignored,
            reviews,
        } in words
        {
            if is_finished(started, &reviews) {
                done += 1;
            } else if !ignored {
                let last = reviews.last().map(|(at, _)| *at);
                left.push((last.filter(|at| *at >= started), word));
            }
        }
        left.sort_by_key(|(last, _)| *last);
        Self {
            left: left.into_iter().map(|(_, word)| word).collect(),
            done,
        }
    }
}

/// Any grade but "again" finishes a word. One that had never been remembered before the drill needs
/// two of them in a row, or one "easy".
fn is_finished(started: DateTime<Utc>, reviews: &[(DateTime<Utc>, Grade)]) -> bool {
    let remembered = |(_, grade): &&(DateTime<Utc>, Grade)| *grade != Grade::Again;
    let (before, since) = reviews.split_at(reviews.partition_point(|(at, _)| *at < started));
    let mut passes = since.iter().rev().take_while(remembered).peekable();
    if passes.peek().is_none() {
        return false;
    }
    before.iter().any(|review| remembered(&review))
        || passes.clone().any(|(_, grade)| *grade == Grade::Easy)
        || passes.count() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use Grade::*;
    use chrono::TimeDelta;

    const START: DateTime<Utc> = DateTime::UNIX_EPOCH;

    /// With the minute of each review. Those before the start are negative.
    fn drilled(word: &str, reviews: &[(i64, Grade)]) -> Drilled {
        let at = |minute| START + TimeDelta::minutes(minute);
        Drilled {
            word: word.into(),
            ignored: false,
            reviews: reviews.iter().map(|&(m, grade)| (at(m), grade)).collect(),
        }
    }

    fn finished(reviews: &[(i64, Grade)]) -> bool {
        Drill::new(START, vec![drilled("猫", reviews)]).done == 1
    }

    #[test]
    fn a_known_word_is_finished_by_any_grade_but_again() {
        assert!(!finished(&[(-5, Good)]));
        assert!(!finished(&[(-5, Good), (1, Again)]));
        for grade in [Hard, Good, Easy] {
            assert!(finished(&[(-5, Good), (1, grade)]));
            assert!(finished(&[(-9, Good), (-5, Again), (1, Again), (2, grade)]));
        }
        // It was undone by a later miss, such as in another chat.
        assert!(!finished(&[(-5, Good), (1, Good), (2, Again)]));
    }

    #[test]
    fn a_new_word_needs_two_passes_in_a_row_or_one_easy() {
        assert!(!finished(&[]));
        assert!(!finished(&[(1, Good)]));
        assert!(!finished(&[(1, Good), (2, Again), (3, Hard)]));
        assert!(finished(&[(1, Good), (2, Again), (3, Hard), (4, Good)]));
        assert!(finished(&[(1, Easy)]));
        assert!(finished(&[(1, Again), (2, Easy)]));
        // One that was only ever missed isn't known either.
        assert!(!finished(&[(-5, Again), (1, Good)]));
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
        let drill = Drill::new(START, words);
        assert_eq!(drill.left, ["四", "五", "二", "一"]);
        assert_eq!(drill.done, 1);
    }

    #[test]
    fn an_ignored_word_only_counts_if_it_was_finished() {
        let ignored = |word, reviews| Drilled {
            ignored: true,
            ..drilled(word, reviews)
        };
        let words = vec![ignored("一", &[(1, Easy)]), ignored("二", &[(2, Again)])];
        let drill = Drill::new(START, words);
        assert_eq!((drill.left.len(), drill.done), (0, 1));
    }
}
