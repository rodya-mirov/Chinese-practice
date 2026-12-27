//! Works out from a word's reviews what state it is in and when it is due, in the way Anki does.
//!
//! FSRS models the memory. The short steps of learning, and the days, are worked out here.

#[cfg(test)]
mod tests;

use chrono::{DateTime, Days, NaiveDate, TimeDelta, TimeZone, Utc};
use fsrs::{FSRS, FSRS6_DEFAULT_PARAMETERS, MemoryState};
use serde::Serialize;

use crate::Grade;

const DAY: u32 = 24 * 60 * 60;

/// Kept in the vocabulary database.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduleSettings {
    /// How long a word waits after each step of learning it, in seconds.
    pub learning_steps: Vec<u32>,
    /// The same for a word that was forgotten.
    pub relearning_steps: Vec<u32>,
    /// A word is due when the chance of remembering it has fallen to this.
    pub recall: f32,
    /// The hour at which a new day starts, in local time.
    pub day_start: u32,
    /// In days. No word goes longer without a review.
    pub maximum_interval: u32,
    /// What FSRS has learned about the user's memory. Its own defaults if this is empty.
    pub parameters: Vec<f32>,
}

impl Default for ScheduleSettings {
    /// Anki's, except for the maximum interval, which is a hundred years there.
    fn default() -> Self {
        Self {
            learning_steps: vec![60, 600],
            relearning_steps: vec![600],
            recall: 0.9,
            day_start: 4,
            maximum_interval: 180,
            parameters: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Never reviewed.
    #[default]
    New,
    /// Not yet through the short steps.
    Learning,
    /// Due after days, not minutes.
    Review,
    /// Forgotten, and going through short steps again.
    Relearning,
}

/// Where a word stands now. A new one has only its state.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Schedule {
    pub state: State,
    /// The days until the chance of remembering it falls to 90%.
    pub stability: Option<f32>,
    /// From 1 to 10.
    pub difficulty: Option<f32>,
    /// The chance of remembering it today.
    pub recall: Option<f32>,
    pub due: Option<DateTime<Utc>>,
    /// The time from the last review until it is due, in seconds.
    #[serde(skip)]
    pub interval: Option<u32>,
    #[serde(skip)]
    pub last_grade: Option<Grade>,
}

/// What reviews have made of a word so far.
struct Progress {
    state: State,
    /// Which of the short steps it is at.
    step: usize,
    memory: MemoryState,
    at: DateTime<Utc>,
    wait: Wait,
    grade: Grade,
}

#[derive(Clone, Copy)]
enum Wait {
    Seconds(u32),
    Days(u32),
}

pub struct Scheduler<Tz: TimeZone> {
    settings: ScheduleSettings,
    fsrs: FSRS,
    zone: Tz,
}

impl<Tz: TimeZone> Scheduler<Tz> {
    pub fn new(settings: ScheduleSettings, zone: Tz) -> Self {
        // The version is chosen by the parameters. FSRS-7 would wait seven weeks after a first
        // "easy", which is long for a word that was just read in a story.
        let default = || FSRS::new(&FSRS6_DEFAULT_PARAMETERS).expect("the defaults are valid");
        let fsrs = if settings.parameters.is_empty() {
            default()
        } else {
            FSRS::new(&settings.parameters).unwrap_or_else(|error| {
                log::warn!("The scheduler’s parameters can’t be used: {error}");
                default()
            })
        };
        Self {
            settings,
            fsrs,
            zone,
        }
    }

    /// Takes every graded review of a word, oldest first.
    pub fn schedule(
        &self,
        reviews: impl IntoIterator<Item = (DateTime<Utc>, Grade)>,
        now: DateTime<Utc>,
    ) -> Schedule {
        let progress = reviews.into_iter().fold(None, |before, (at, grade)| {
            Some(self.review(before, at, grade))
        });
        let Some(progress) = progress else {
            return Schedule::default();
        };
        let (due, interval) = match progress.wait {
            Wait::Seconds(seconds) => {
                let wait = TimeDelta::seconds(seconds.into());
                (progress.at + wait, seconds)
            }
            Wait::Days(days) => {
                let day = self.day(progress.at) + Days::new(days.into());
                (self.start(day), days.saturating_mul(DAY))
            }
        };
        let elapsed = self.days_between(progress.at, now);
        let recall = self.fsrs.current_retrievability(progress.memory, elapsed);
        Schedule {
            state: progress.state,
            stability: Some(progress.memory.stability),
            difficulty: Some(progress.memory.difficulty),
            recall: Some(recall),
            due: Some(due),
            interval: Some(interval),
            last_grade: Some(progress.grade),
        }
    }

    fn review(&self, before: Option<Progress>, at: DateTime<Utc>, grade: Grade) -> Progress {
        let elapsed = before
            .as_ref()
            .map_or(0.0, |before| self.days_between(before.at, at));
        let next = self
            .fsrs
            .next_states_with_elapsed_days(
                before.as_ref().map(|before| before.memory),
                self.settings.recall,
                elapsed,
            )
            .expect("valid parameters give valid states");

        let (state, step) = before
            .as_ref()
            .map_or((State::New, 0), |before| (before.state, before.step));
        // At least a day, and a better grade never comes back sooner than a worse one.
        let days = |interval: f32| (interval.round() as u32).max(1);
        let hard = days(next.hard.interval);
        let good = match state {
            State::Review => days(next.good.interval).max(hard + 1),
            _ => days(next.good.interval),
        };
        let easy = days(next.easy.interval).max(good + 1);
        let (memory, days) = match grade {
            Grade::Again => (next.again.memory, days(next.again.interval)),
            Grade::Hard => (next.hard.memory, hard),
            Grade::Good => (next.good.memory, good),
            Grade::Easy => (next.easy.memory, easy),
        };

        let (steps, short) = match state {
            State::New | State::Learning => (&self.settings.learning_steps, State::Learning),
            State::Review | State::Relearning => {
                (&self.settings.relearning_steps, State::Relearning)
            }
        };
        let stays = match (state, grade) {
            (_, Grade::Again) => Some(0),
            (State::Review, _) | (_, Grade::Easy) => None,
            (_, Grade::Hard) => Some(step),
            (_, Grade::Good) => Some(step + 1),
        };
        let wait = stays.and_then(|step| {
            let wait = *steps.get(step)?;
            Some(match (step, grade) {
                // Between "again" and "good".
                (0, Grade::Hard) => match steps.get(1) {
                    Some(next) => wait.midpoint(*next),
                    None => wait.saturating_mul(3) / 2,
                },
                _ => wait,
            })
        });
        let (state, step, wait) = match wait {
            Some(seconds) => (short, stays.unwrap_or(0), Wait::Seconds(seconds)),
            None => {
                let days = days.min(self.settings.maximum_interval);
                (State::Review, 0, Wait::Days(days))
            }
        };
        Progress {
            state,
            step,
            memory,
            at,
            wait,
            grade,
        }
    }

    /// The day that a time belongs to. The small hours belong to the day before.
    fn day(&self, at: DateTime<Utc>) -> NaiveDate {
        let local = at.with_timezone(&self.zone).naive_local();
        (local - TimeDelta::hours(self.settings.day_start.into())).date()
    }

    fn start(&self, day: NaiveDate) -> DateTime<Utc> {
        let start = day
            .and_hms_opt(self.settings.day_start, 0, 0)
            .expect("the hour is less than 24");
        let local = self.zone.from_local_datetime(&start).earliest();
        // When the clocks go forward, that hour may not exist.
        let local = local.or_else(|| {
            let later = start + TimeDelta::hours(1);
            self.zone.from_local_datetime(&later).earliest()
        });
        local.map_or_else(|| start.and_utc(), |start| start.with_timezone(&Utc))
    }

    /// Whole days, by the date. None, if the clock was set back.
    fn days_between(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> f32 {
        let days = self.day(to).signed_duration_since(self.day(from));
        days.num_days().max(0) as f32
    }
}
