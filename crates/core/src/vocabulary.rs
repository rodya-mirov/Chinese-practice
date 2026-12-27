//! The user's words, and a log of how each has been practised. One self-contained file.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, params};
use uuid::Uuid;

use crate::database::{self, OpenError};

/// A written word. One with several readings, such as 长, is still one word.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedWord {
    pub word: Word,
    /// The names of the lists it is in, oldest list first.
    pub lists: Vec<String>,
}

/// How well a word was remembered, on Anki's scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// One test of a word. Together they are enough to work out a schedule as Anki does.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub id: Uuid,
    /// The simplified form of a word in the database.
    pub word: String,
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
}

impl From<OpenError> for VocabularyError {
    fn from(error: OpenError) -> Self {
        match error {
            OpenError::Folder(error) => Self::Folder(error),
            OpenError::Database(error) => Self::Database(error),
            OpenError::TooNew => Self::TooNew,
        }
    }
}

/// Only ever add to the end.
///
/// The ids of words, lists and their links only keep the order in which they were added.
const MIGRATIONS: &[&str] = &["
    CREATE TABLE words (
        id INTEGER PRIMARY KEY,
        simplified TEXT NOT NULL UNIQUE CHECK (simplified <> ''),
        traditional TEXT NOT NULL,
        pinyin TEXT NOT NULL,
        meaning TEXT NOT NULL,
        ignored INTEGER NOT NULL DEFAULT 0 CHECK (ignored IN (0, 1))
    ) STRICT;
    CREATE TABLE lists (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL UNIQUE CHECK (name <> '')
    ) STRICT;
    CREATE TABLE list_words (
        id INTEGER PRIMARY KEY,
        list INTEGER NOT NULL REFERENCES lists (id),
        word TEXT NOT NULL REFERENCES words (simplified),
        UNIQUE (list, word)
    ) STRICT;
    CREATE TABLE reviews (
        id TEXT PRIMARY KEY NOT NULL,
        word TEXT NOT NULL REFERENCES words (simplified),
        at TEXT NOT NULL,
        grade INTEGER CHECK (grade BETWEEN 1 AND 4),
        kind TEXT NOT NULL,
        interval_before_s INTEGER,
        interval_after_s INTEGER,
        ease REAL,
        took_ms INTEGER
    ) STRICT;
    CREATE INDEX reviews_by_word ON reviews (word, at);
    -- Words that aren't in the database are logged too, so there is no reference to it.
    CREATE TABLE word_events (
        id TEXT PRIMARY KEY NOT NULL,
        word TEXT NOT NULL,
        at TEXT NOT NULL,
        message TEXT,
        kind TEXT NOT NULL
    ) STRICT;
    CREATE INDEX word_events_by_word ON word_events (word, at);
"];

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

    /// Puts words in a list, in this order, and makes the list if it is new. Words that are
    /// already in the database are only put in the list, not changed. Returns how many weren't.
    /// If anything fails, nothing is added.
    pub fn add_words(&self, list: &str, words: &[Word]) -> Result<usize, VocabularyError> {
        let mut db = self.open()?;
        let update = db.transaction()?;
        update.execute(
            "INSERT INTO lists (name) VALUES (?1) ON CONFLICT (name) DO NOTHING",
            [list],
        )?;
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
            update.execute(
                "INSERT INTO list_words (list, word)
                 VALUES ((SELECT id FROM lists WHERE name = ?1), ?2)
                 ON CONFLICT (list, word) DO NOTHING",
                [list, &word.simplified],
            )?;
        }
        update.commit()?;
        Ok(added)
    }

    /// Every word, in the order they were added.
    pub fn words(&self) -> Result<Vec<ListedWord>, VocabularyError> {
        let mut db = self.open()?;
        // Both queries see the same state, even if another window is adding words.
        let db = db.transaction()?;
        let mut lists: HashMap<String, Vec<String>> = HashMap::new();
        let mut query = db.prepare(
            "SELECT word, name FROM list_words JOIN lists ON lists.id = list ORDER BY lists.id",
        )?;
        for row in query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))? {
            let (word, list) = row?;
            lists.entry(word).or_default().push(list);
        }
        let mut query = db.prepare(&format!("SELECT {WORD} FROM words ORDER BY id"))?;
        let words = query.query_map([], |row| {
            let word = read_word(row)?;
            let lists = lists.remove(&word.simplified).unwrap_or_default();
            Ok(ListedWord { word, lists })
        })?;
        Ok(words.collect::<Result<_, _>>()?)
    }

    pub fn word(&self, simplified: &str) -> Result<Option<Word>, VocabularyError> {
        let sql = format!("SELECT {WORD} FROM words WHERE simplified = ?1");
        let word = self.open()?.query_row(&sql, [simplified], read_word);
        Ok(word.optional()?)
    }

    /// Does nothing if a review with this id is there already.
    pub fn add_review(&self, review: &Review) -> Result<(), VocabularyError> {
        self.open()?.execute(
            "INSERT INTO reviews (id, word, at, grade, kind, interval_before_s, interval_after_s,
                                  ease, took_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT (id) DO NOTHING",
            params![
                review.id.to_string(),
                review.word,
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

    /// A word's reviews, oldest first.
    pub fn reviews(&self, word: &str) -> Result<Vec<Review>, VocabularyError> {
        let db = self.open()?;
        let mut query = db.prepare(
            "SELECT id, word, at, grade, kind, interval_before_s, interval_after_s, ease, took_ms
             FROM reviews WHERE word = ?1 ORDER BY at, id",
        )?;
        let reviews = query.query_map([word], |row| {
            let grade: Option<u8> = row.get(3)?;
            Ok(Review {
                id: read_id(row, 0)?,
                word: row.get(1)?,
                at: row.get(2)?,
                grade: grade
                    .map(|grade| find(3, Grade::ALL, |known| known as u8 == grade))
                    .transpose()?,
                kind: read_name(row, 4, ReviewKind::ALL, ReviewKind::name)?,
                interval_before: row.get(5)?,
                interval_after: row.get(6)?,
                ease: row.get(7)?,
                took_ms: row.get(8)?,
            })
        })?;
        Ok(reviews.collect::<Result<_, _>>()?)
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
        Ok(database::open(&self.path, MIGRATIONS)?)
    }
}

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
