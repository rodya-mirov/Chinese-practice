//! Counts the words by when they are next up for review.

use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};

use super::ScheduledWord;
use crate::schedule::State;

/// How many days ahead count as the next week.
const WEEK: u64 = 7;
/// How many days the forecast covers.
const FORECAST: u64 = 14;

/// Words that are counted together. Ignored ones are never up for review, so they are in none. Every
/// other word is in exactly one of the first four.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    /// Never reviewed.
    New,
    /// Up for review now, without the new ones.
    Due,
    /// Not yet due, but within the next 7 days.
    Week,
    /// Due after that.
    Later,
    /// Not yet due, but on this day.
    Day(NaiveDate),
}

impl Group {
    pub(super) fn has(self, word: &ScheduledWord, today: NaiveDate) -> bool {
        if word.word.ignored {
            return false;
        }
        let new = word.schedule.state == State::New;
        let coming = !new && !word.up;
        let day = word.schedule.due_day;
        let this_week = day.is_some_and(|day| day <= today + Days::new(WEEK));
        match self {
            Self::New => new,
            Self::Due => !new && word.up,
            Self::Week => coming && this_week,
            Self::Later => coming && !this_week,
            Self::Day(date) => coming && day == Some(date),
        }
    }
}

/// How many words are in each group, of the whole vocabulary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outlook {
    pub new: usize,
    pub due: usize,
    pub week: usize,
    pub later: usize,
    /// The next 14 days, starting tomorrow.
    pub days: Vec<DayAhead>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DayAhead {
    pub date: NaiveDate,
    /// How many words come due.
    pub words: usize,
}

impl Outlook {
    pub(super) fn new(words: &[ScheduledWord], today: NaiveDate) -> Self {
        let count = |group: Group| words.iter().filter(|word| group.has(word, today)).count();
        Self {
            new: count(Group::New),
            due: count(Group::Due),
            week: count(Group::Week),
            later: count(Group::Later),
            days: (1..=FORECAST)
                .map(|ahead| today + Days::new(ahead))
                .map(|date| DayAhead {
                    date,
                    words: count(Group::Day(date)),
                })
                .collect(),
        }
    }
}
