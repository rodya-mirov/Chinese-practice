//! The user's words, and a log of how each has been practised. One self-contained file.

mod backups;
mod constructions;
mod outlook;
mod search;
#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::database::{self, OpenError};
use crate::drill::{CardId, Drill, Drilled};
use crate::schedule::{Schedule, ScheduleSettings, Scheduler, State};
use crate::{SavedPractice, StoryOptions};

pub use backups::{Backup, BackupReason};
pub use constructions::ListedConstruction;
pub use outlook::{DayAhead, Group, Outlook};

/// A written word. One with several readings, such as 长, is still one word.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Word {
    /// What identifies the word.
    pub simplified: String,
    pub traditional: String,
    /// With tone marks.
    pub pinyin: String,
    pub meaning: String,
    /// The user doesn't want to practise it.
    pub ignored: bool,
}

/// A word, and where it stands now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScheduledWord {
    #[serde(flatten)]
    pub word: Word,
    #[serde(flatten)]
    pub schedule: Schedule,
    /// Whether it is up for review: new or due, and not ignored.
    pub up: bool,
}

/// A word or a construction, and where it stands.
trait Listed {
    fn ignored(&self) -> bool;
    fn up(&self) -> bool;
    fn schedule(&self) -> &Schedule;
}

impl Listed for ScheduledWord {
    fn ignored(&self) -> bool {
        self.word.ignored
    }

    fn up(&self) -> bool {
        self.up
    }

    fn schedule(&self) -> &Schedule {
        &self.schedule
    }
}

/// How to sort words by when they are next up for review. Ignored ones never are, so they come last
/// either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewOrder {
    /// New words, then the longest overdue.
    Soonest,
    /// The reverse, so new words come after all the others.
    Latest,
}

/// How many words are up for review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct UpForReview {
    pub due: usize,
    pub new: usize,
}

/// How well a word was remembered, on Anki's scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

impl Grade {
    const ALL: &[Self] = &[Self::Again, Self::Hard, Self::Good, Self::Easy];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewKind {
    Learning,
    Review,
    /// Learning a word again after forgetting it.
    Relearning,
    /// The schedule was changed by hand, without a test.
    Manual,
}

impl ReviewKind {
    const ALL: &[Self] = &[Self::Learning, Self::Review, Self::Relearning, Self::Manual];

    /// How it is stored.
    fn name(self) -> &'static str {
        match self {
            Self::Learning => "learning",
            Self::Review => "review",
            Self::Relearning => "relearning",
            Self::Manual => "manual",
        }
    }
}

/// One test of a word or a construction. Together they are enough to work out a schedule as Anki does.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub id: Uuid,
    /// What was tested. Words have to be in the database.
    pub card: CardId,
    pub at: DateTime<Utc>,
    /// `None` if nothing was tested.
    pub grade: Option<Grade>,
    pub kind: ReviewKind,
    /// The time until the word was due, in seconds, as it was before the review.
    pub interval_before: Option<u32>,
    /// The same, as the review left it.
    pub interval_after: Option<u32>,
    /// What an interval is multiplied by after a good review. Only Anki's older scheduler has one.
    pub ease: Option<f64>,
    pub took_ms: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// It was in a text shown to the user.
    Seen,
    /// The user wrote it.
    Used,
    LookedUp,
}

impl EventKind {
    const ALL: &[Self] = &[Self::Seen, Self::Used, Self::LookedUp];

    /// How it is stored.
    fn name(self) -> &'static str {
        match self {
            Self::Seen => "seen",
            Self::Used => "used",
            Self::LookedUp => "looked_up",
        }
    }
}

/// Something that happened to a word outside a review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordEvent {
    pub id: Uuid,
    /// The simplified form. It doesn't have to be in the database.
    pub word: String,
    pub at: DateTime<Utc>,
    /// The id of the story or message it was in.
    pub message: Option<Uuid>,
    pub kind: EventKind,
}

#[derive(Debug, thiserror::Error)]
pub enum VocabularyError {
    #[error("Couldn’t open the vocabulary: {0}")]
    Folder(std::io::Error),
    #[error("Couldn’t use the vocabulary: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("The vocabulary was made by a newer version of this app.")]
    TooNew,
    #[error("The file for the vocabulary is another program’s database.")]
    Foreign,
    #[error(
        "Your vocabulary has to be updated for this version of the app, but it couldn’t be backed \
         up first: {0}. It hasn’t changed."
    )]
    NotBackedUp(std::io::Error),
    #[error("Couldn’t use the folder for backups: {0}")]
    Backup(std::io::Error),
    #[error("That backup isn’t there any more.")]
    NoBackup,
    #[error("The backup can’t be used, because {0}. Your vocabulary hasn’t changed.")]
    BadBackup(&'static str),
}

impl From<OpenError> for VocabularyError {
    fn from(error: OpenError) -> Self {
        match error {
            OpenError::Folder(error) => Self::Folder(error),
            OpenError::Database(error) => Self::Database(error),
            OpenError::TooNew => Self::TooNew,
            OpenError::Foreign => Self::Foreign,
            OpenError::Backup(error) => Self::NotBackedUp(error),
        }
    }
}

/// Only ever add to the end. See `saved/README.md`.
///
/// The ids of words only keep the order in which they were added.
const MIGRATIONS: &[&str] = &[
    include_str!("../saved/vocabulary/migration-1.sql"),
    include_str!("../saved/vocabulary/migration-2.sql"),
    include_str!("../saved/vocabulary/migration-3.sql"),
    include_str!("../saved/vocabulary/migration-4.sql"),
    include_str!("../saved/vocabulary/migration-5.sql"),
    include_str!("../saved/vocabulary/migration-6.sql"),
];

/// The file is opened for each use, so a problem with it can clear up without a restart.
pub struct Vocabulary {
    path: PathBuf,
}

impl Vocabulary {
    /// The file and its folder are created when first needed.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Creates or updates the file now, so that a problem with it is in the log from the start.
    pub fn prepare(&self) {
        if let Err(error) = self.open() {
            log::warn!("{error}");
        }
    }

    /// Adds words, in this order. Ones that are already there aren't changed. Returns how many were
    /// new. If anything fails, nothing is added.
    pub fn add_words(&self, words: &[Word]) -> Result<usize, VocabularyError> {
        let mut db = self.open()?;
        let update = db.transaction()?;
        let mut added = 0;
        for word in words {
            added += update.execute(
                "INSERT INTO words (simplified, traditional, pinyin, meaning, ignored)
                 VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (simplified) DO NOTHING",
                params![
                    word.simplified,
                    word.traditional,
                    word.pinyin,
                    word.meaning,
                    word.ignored
                ],
            )?;
        }
        update.commit()?;
        Ok(added)
    }

    /// Every word, in the order they were added.
    pub fn words(&self) -> Result<Vec<Word>, VocabularyError> {
        let db = self.open()?;
        let mut query = db.prepare(&format!("SELECT {WORD} FROM words ORDER BY id"))?;
        let words = query.query_map([], read_word)?;
        Ok(words.collect::<Result<_, _>>()?)
    }

    /// The words that match by their characters, pinyin (with or without tones) or meaning. Exact
    /// matches come first. A blank query finds every word.
    ///
    /// With a group, only the words in it are found. With an order they are sorted by that instead,
    /// and only ties stay as they were.
    pub fn search<Tz: TimeZone>(
        &self,
        query: &str,
        group: Option<Group>,
        order: Option<ReviewOrder>,
        now: &DateTime<Tz>,
    ) -> Result<Vec<ScheduledWord>, VocabularyError> {
        let (today, words) = self.schedule_today(now)?;
        Ok(matching(words, query, group, order, today))
    }

    /// Words for a new story to practise, as many as asked for if there are that many: first those
    /// last graded "again", then other due ones, starting with the one closest to being forgotten,
    /// then new ones. If too few are up for review, the rest are picked at random.
    ///
    /// A failure is only logged, because a story without them is better than none.
    pub fn for_story<Tz: TimeZone>(&self, count: usize, now: &DateTime<Tz>) -> Vec<String> {
        let count = count.min(StoryOptions::MOST_REVIEW_WORDS);
        if count == 0 {
            return Vec::new();
        }
        let mut words = self.schedule(now).unwrap_or_else(|error| {
            log::warn!("The story has no words to practise. {error}");
            Vec::new()
        });
        words.retain(|word| !word.word.ignored);
        let chosen = pick(words, count);
        chosen
            .into_iter()
            .map(|word| word.word.simplified)
            .collect()
    }

    /// How much there is to practise.
    pub fn up_for_review<Tz: TimeZone>(
        &self,
        now: &DateTime<Tz>,
    ) -> Result<UpForReview, VocabularyError> {
        let words = self.schedule(now)?;
        let (new, due): (Vec<_>, Vec<_>) = words
            .iter()
            .filter(|word| word.up)
            .partition(|word| word.schedule.state == State::New);
        Ok(UpForReview {
            due: due.len(),
            new: new.len(),
        })
    }

    /// How many words are new, due and coming up.
    pub fn outlook<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> Result<Outlook, VocabularyError> {
        let (today, words) = self.schedule_today(now)?;
        Ok(Outlook::new(&words, today))
    }

    /// Sets whether the user wants to leave these words out of practice. Returns the ones that this
    /// changed. If anything fails, nothing is changed.
    pub fn set_ignored(
        &self,
        words: &[String],
        ignored: bool,
    ) -> Result<Vec<String>, VocabularyError> {
        let mut db = self.open()?;
        let update = db.transaction()?;
        let mut changed = Vec::new();
        for word in words {
            let rows = update.execute(
                "UPDATE words SET ignored = ?2 WHERE simplified = ?1 AND ignored <> ?2",
                params![word, ignored],
            )?;
            if rows > 0 {
                changed.push(word.clone());
            }
        }
        update.commit()?;
        Ok(changed)
    }

    pub fn word(&self, simplified: &str) -> Result<Option<Word>, VocabularyError> {
        let sql = format!("SELECT {WORD} FROM words WHERE simplified = ?1");
        let word = self.open()?.query_row(&sql, [simplified], read_word);
        Ok(word.optional()?)
    }

    /// Records how well the user remembered a card just now, after thinking for this long. Returns
    /// the review's id, for [`Self::undo`].
    pub fn grade<Tz: TimeZone>(
        &self,
        card: &CardId,
        grade: Grade,
        took_ms: u32,
        now: &DateTime<Tz>,
    ) -> Result<Uuid, VocabularyError> {
        let scheduler = Scheduler::new(read_settings(&self.open()?)?, now.timezone());
        let now = now.to_utc();
        let reviews = self.reviews(card)?.into_iter();
        let mut reviews: Vec<_> = reviews
            .filter_map(|review| Some((review.at, review.grade?)))
            .collect();
        reviews.sort_by_key(|(at, _)| *at);
        let before = scheduler.schedule(reviews.iter().copied(), now);
        reviews.push((now, grade));
        let after = scheduler.schedule(reviews, now);
        let id = Uuid::new_v4();
        self.add_review(&Review {
            id,
            card: card.clone(),
            at: now,
            grade: Some(grade),
            kind: match before.state {
                State::New | State::Learning => ReviewKind::Learning,
                State::Review => ReviewKind::Review,
                State::Relearning => ReviewKind::Relearning,
            },
            interval_before: before.interval,
            interval_after: after.interval,
            ease: None,
            // Longer than this, and the user was doing something else. Anki does the same.
            took_ms: Some(took_ms.min(60_000)),
        })?;
        Ok(id)
    }

    /// Makes a review count for nothing, as if it had never been given. It stays in the log.
    pub fn undo(&self, review: Uuid) -> Result<(), VocabularyError> {
        self.add_undone(review, Utc::now())
    }

    fn add_undone(&self, review: Uuid, at: DateTime<Utc>) -> Result<(), VocabularyError> {
        self.open()?.execute(
            "INSERT INTO undone_reviews (review, at) VALUES (?1, ?2)
             ON CONFLICT (review) DO NOTHING",
            params![review.to_string(), at],
        )?;
        Ok(())
    }

    /// How far the practising of a chat has come.
    pub fn drill<Tz: TimeZone>(
        &self,
        practice: &SavedPractice,
        now: &DateTime<Tz>,
    ) -> Result<Drill, VocabularyError> {
        let db = self.open()?;
        let scheduler = Scheduler::new(read_settings(&db)?, now.timezone());
        let drilled = practice.card_ids().map(|card| {
            // One that isn't in the vocabulary can't be graded.
            let sql = match &card {
                CardId::Word(_) => "SELECT ignored FROM words WHERE simplified = ?1",
                CardId::Construction(_) => {
                    "SELECT ignored FROM constructions WHERE construction = ?1"
                }
            };
            let log = ReviewLog::of(&card);
            let ignored = db.query_row(sql, [log.key], |row| row.get(0));
            let ignored = ignored.optional()?.unwrap_or(true);
            let (table, name) = (log.table, log.name);
            let mut reviews = db.prepare(&format!(
                "SELECT at, grade FROM {table}
                 WHERE {name} = ?1 AND grade IS NOT NULL AND {COUNTS}"
            ))?;
            let reviews =
                reviews.query_map([log.key], |row| Ok((row.get(0)?, read_grade(row, 1)?)))?;
            let mut reviews: Vec<_> = reviews.collect::<Result<_, _>>()?;
            reviews.sort_by_key(|(at, _)| *at);
            Ok(Drilled {
                card,
                ignored,
                reviews,
            })
        });
        let drilled = drilled.collect::<Result<_, VocabularyError>>()?;
        let now = now.to_utc();
        Ok(Drill::new(practice.started, drilled, &scheduler, now))
    }

    /// Does nothing if a review with this id is there already.
    pub fn add_review(&self, review: &Review) -> Result<(), VocabularyError> {
        let ReviewLog { table, name, key } = ReviewLog::of(&review.card);
        self.open()?.execute(
            &format!(
                "INSERT INTO {table} (id, {name}, at, grade, kind, interval_before_s,
                                      interval_after_s, ease, took_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT (id) DO NOTHING"
            ),
            params![
                review.id.to_string(),
                key,
                review.at,
                review.grade.map(|grade| grade as u8),
                review.kind.name(),
                review.interval_before,
                review.interval_after,
                review.ease,
                review.took_ms
            ],
        )?;
        Ok(())
    }

    /// A card's reviews, oldest first, without those that were undone.
    pub fn reviews(&self, card: &CardId) -> Result<Vec<Review>, VocabularyError> {
        let ReviewLog { table, name, key } = ReviewLog::of(card);
        let db = self.open()?;
        let mut query = db.prepare(&format!(
            "SELECT id, at, grade, kind, interval_before_s, interval_after_s, ease, took_ms
             FROM {table} WHERE {name} = ?1 AND {COUNTS} ORDER BY at, id"
        ))?;
        let reviews = query.query_map([key], |row| {
            let graded = row.get::<_, Option<u8>>(2)?.is_some();
            Ok(Review {
                id: read_id(row, 0)?,
                card: card.clone(),
                at: row.get(1)?,
                grade: graded.then(|| read_grade(row, 2)).transpose()?,
                kind: read_name(row, 3, ReviewKind::ALL, ReviewKind::name)?,
                interval_before: row.get(4)?,
                interval_after: row.get(5)?,
                ease: row.get(6)?,
                took_ms: row.get(7)?,
            })
        })?;
        Ok(reviews.collect::<Result<_, _>>()?)
    }

    /// Every word, in the order they were added, with where it stands now.
    pub fn schedule<Tz: TimeZone>(
        &self,
        now: &DateTime<Tz>,
    ) -> Result<Vec<ScheduledWord>, VocabularyError> {
        Ok(self.schedule_today(now)?.1)
    }

    /// The same, with the scheduler's day that it is now.
    fn schedule_today<Tz: TimeZone>(
        &self,
        now: &DateTime<Tz>,
    ) -> Result<(NaiveDate, Vec<ScheduledWord>), VocabularyError> {
        let db = self.open()?;
        let scheduler = Scheduler::new(read_settings(&db)?, now.timezone());
        let now = now.to_utc();
        let mut reviews = graded_reviews(&db, "reviews", "word")?;
        let mut query = db.prepare(&format!("SELECT {WORD} FROM words ORDER BY id"))?;
        let words = query.query_map([], read_word)?;
        let words = words
            .map(|word| {
                let word = word?;
                let reviews = reviews.remove(&word.simplified).unwrap_or_default();
                let schedule = scheduler.schedule(reviews, now);
                Ok(ScheduledWord {
                    up: !word.ignored && schedule.due.is_none_or(|due| due <= now),
                    word,
                    schedule,
                })
            })
            .collect::<Result<_, VocabularyError>>()?;
        Ok((scheduler.day(now), words))
    }

    /// Does nothing if an event with this id is there already.
    pub fn add_event(&self, event: &WordEvent) -> Result<(), VocabularyError> {
        self.open()?.execute(
            "INSERT INTO word_events (id, word, at, message, kind) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO NOTHING",
            params![
                event.id.to_string(),
                event.word,
                event.at,
                event.message.map(|id| id.to_string()),
                event.kind.name()
            ],
        )?;
        Ok(())
    }

    /// Records that the user looked a word up just now, in this story or message. A failure is only
    /// logged, because it shouldn't get in the way of reading.
    pub fn log_lookup(&self, word: String, message: Option<Uuid>) {
        let event = WordEvent {
            id: Uuid::new_v4(),
            word,
            at: Utc::now(),
            message,
            kind: EventKind::LookedUp,
        };
        if let Err(error) = self.add_event(&event) {
            log::warn!("A lookup wasn’t recorded. {error}");
        }
    }

    /// When a word was looked up, newest first.
    pub fn lookups(&self, word: &str) -> Result<Vec<DateTime<Utc>>, VocabularyError> {
        let events = self.events(word)?.into_iter().rev();
        let lookups = events.filter(|event| event.kind == EventKind::LookedUp);
        Ok(lookups.map(|event| event.at).collect())
    }

    /// How often each word was looked up in these stories and messages, without those that weren't.
    pub fn lookups_in(&self, messages: &[Uuid]) -> Result<BTreeMap<String, u32>, VocabularyError> {
        let db = self.open()?;
        let mut query = db.prepare(
            "SELECT word, count(*) FROM word_events WHERE message = ?1 AND kind = ?2 GROUP BY word",
        )?;
        let mut lookups = BTreeMap::new();
        for message in messages {
            let mut rows = query.query([&message.to_string(), EventKind::LookedUp.name()])?;
            while let Some(row) = rows.next()? {
                *lookups.entry(row.get(0)?).or_default() += row.get::<_, u32>(1)?;
            }
        }
        Ok(lookups)
    }

    /// What happened to a word, oldest first.
    pub fn events(&self, word: &str) -> Result<Vec<WordEvent>, VocabularyError> {
        let db = self.open()?;
        let mut query = db.prepare(
            "SELECT id, word, at, message, kind FROM word_events WHERE word = ?1 ORDER BY at, id",
        )?;
        let events = query.query_map([word], |row| {
            let message: Option<String> = row.get(3)?;
            Ok(WordEvent {
                id: read_id(row, 0)?,
                word: row.get(1)?,
                at: row.get(2)?,
                message: message.map(|id| parse_id(3, &id)).transpose()?,
                kind: read_name(row, 4, EventKind::ALL, EventKind::name)?,
            })
        })?;
        Ok(events.collect::<Result<_, _>>()?)
    }

    fn open(&self) -> Result<Connection, VocabularyError> {
        let backup = || database::before_update(&self.path);
        let mut db = database::open(&self.path, MIGRATIONS, Some(&backup))?;
        constructions::update(&mut db)?;
        Ok(db)
    }
}

/// What matches a search, as [`Vocabulary::search`] describes it for words.
fn matching<T: Listed + search::Searched>(
    mut all: Vec<T>,
    query: &str,
    group: Option<Group>,
    order: Option<ReviewOrder>,
    today: NaiveDate,
) -> Vec<T> {
    if let Some(group) = group {
        all.retain(|item| group.has(item, today));
    }
    let mut found = search::search(all, query);
    // A new one has no due date, and `None` comes before any date.
    let due = |item: &T| item.schedule().due.filter(|_| !item.ignored());
    match order {
        Some(ReviewOrder::Soonest) => found.sort_by_key(|item| (item.ignored(), due(item))),
        Some(ReviewOrder::Latest) => {
            found.sort_by_key(|item| (item.ignored(), Reverse(due(item))));
        }
        None => {}
    }
    found
}

/// Picks what a story should practise.
fn pick<T: Listed>(all: Vec<T>, count: usize) -> Vec<T> {
    let (mut up, mut others): (Vec<_>, Vec<_>) = all.into_iter().partition(Listed::up);
    // The new ones stay in the order they were added.
    up.sort_by(|a, b| {
        let (a, b) = (a.schedule(), b.schedule());
        let rank = |schedule: &Schedule| match schedule.last_grade {
            Some(Grade::Again) => 0,
            Some(_) => 1,
            None => 2,
        };
        let recall = |schedule: &Schedule| schedule.recall.unwrap_or(1.0);
        let closest = || recall(a).total_cmp(&recall(b));
        rank(a).cmp(&rank(b)).then_with(closest)
    });
    // Not those that are due soonest, or every story would have the same ones until they are due.
    fastrand::shuffle(&mut others);
    up.into_iter().chain(others).take(count).collect()
}

/// A setting that is missing or makes no sense has its default.
fn read_settings(db: &Connection) -> Result<ScheduleSettings, VocabularyError> {
    let mut query = db.prepare("SELECT name, value FROM settings")?;
    let saved = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let saved: HashMap<String, String> = saved.collect::<Result<_, _>>()?;
    fn read<T: DeserializeOwned>(
        saved: &HashMap<String, String>,
        name: &str,
        makes_sense: impl Fn(&T) -> bool,
        default: T,
    ) -> T {
        let value = saved
            .get(name)
            .and_then(|json| serde_json::from_str(json).ok());
        value.filter(makes_sense).unwrap_or_else(|| {
            log::warn!("The vocabulary’s setting “{name}” can’t be used, so it has its default.");
            default
        })
    }
    let default = ScheduleSettings::default();
    Ok(ScheduleSettings {
        recall: read(
            &saved,
            "recall",
            |r| (0.7..=0.99).contains(r),
            default.recall,
        ),
        day_start: read(&saved, "day_start", |hour| *hour < 24, default.day_start),
        maximum_interval: read(
            &saved,
            "maximum_interval",
            |days| (1..=36_500).contains(days),
            default.maximum_interval,
        ),
        parameters: read(&saved, "parameters", |_| true, default.parameters),
    })
}

/// Where the reviews of a card are.
struct ReviewLog<'a> {
    table: &'static str,
    /// The column that says what was reviewed, and what it has for this card.
    name: &'static str,
    key: &'a str,
}

impl<'a> ReviewLog<'a> {
    fn of(card: &'a CardId) -> Self {
        let (table, name, key) = match card {
            CardId::Word(word) => ("reviews", "word", word),
            CardId::Construction(id) => ("construction_reviews", "construction", id),
        };
        Self { table, name, key }
    }
}

/// By what was reviewed.
type GradedReviews = HashMap<String, Vec<(DateTime<Utc>, Grade)>>;

/// The graded reviews of everything in a table, oldest first. One without a grade was no test, so it
/// says nothing about the memory.
fn graded_reviews(
    db: &Connection,
    table: &str,
    name: &str,
) -> Result<GradedReviews, VocabularyError> {
    let mut reviews = GradedReviews::new();
    let mut query = db.prepare(&format!(
        "SELECT {name}, at, grade FROM {table} WHERE grade IS NOT NULL AND {COUNTS}"
    ))?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let of_one = reviews.entry(row.get(0)?).or_default();
        of_one.push((row.get(1)?, read_grade(row, 2)?));
    }
    for of_one in reviews.values_mut() {
        of_one.sort_by_key(|(at, _)| *at);
    }
    Ok(reviews)
}

/// Leaves out the reviews that were undone.
const COUNTS: &str = "id NOT IN (SELECT review FROM undone_reviews)";

/// The columns that [`read_word`] expects.
const WORD: &str = "simplified, traditional, pinyin, meaning, ignored";

fn read_word(row: &Row) -> rusqlite::Result<Word> {
    Ok(Word {
        simplified: row.get(0)?,
        traditional: row.get(1)?,
        pinyin: row.get(2)?,
        meaning: row.get(3)?,
        ignored: row.get(4)?,
    })
}

fn read_grade(row: &Row, column: usize) -> rusqlite::Result<Grade> {
    let grade: u8 = row.get(column)?;
    find(column, Grade::ALL, |known| known as u8 == grade)
}

fn read_id(row: &Row, column: usize) -> rusqlite::Result<Uuid> {
    parse_id(column, &row.get::<_, String>(column)?)
}

fn parse_id(column: usize, id: &str) -> rusqlite::Result<Uuid> {
    Uuid::parse_str(id).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(error))
    })
}

fn read_name<T: Copy>(
    row: &Row,
    column: usize,
    all: &[T],
    name: fn(T) -> &'static str,
) -> rusqlite::Result<T> {
    let stored: String = row.get(column)?;
    find(column, all, |known| name(known) == stored)
}

fn find<T: Copy>(column: usize, all: &[T], matches: impl Fn(T) -> bool) -> rusqlite::Result<T> {
    let found = all.iter().copied().find(|&known| matches(known));
    found.ok_or_else(|| {
        let error = "not a value this app knows".into();
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, error)
    })
}
