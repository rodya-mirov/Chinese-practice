//! A permanent record of what model requests cost, in a file separate from any vocabulary.

mod summary;

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, TransactionBehavior, params};

pub use summary::{Bar, Period, Series, Split, Summary, Totals, summarize};

/// What a request was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    InitialStory,
    Conversation,
}

impl Action {
    /// How it is stored. Changing one would split its history in two.
    pub fn name(self) -> &'static str {
        match self {
            Self::InitialStory => "initial story",
            Self::Conversation => "conversation",
        }
    }
}

/// One request that was, or may have been, charged for.
#[derive(Debug, Clone, PartialEq)]
pub struct Expense {
    pub at: DateTime<Utc>,
    /// In US dollars. `None` if the cost never arrived, which doesn't mean it was free.
    pub cost: Option<f64>,
    pub model: String,
    /// An [`Action`]'s name. Kept as text so that a record from a newer version still loads.
    pub action: String,
}

#[derive(Debug, thiserror::Error)]
pub enum SpendingError {
    #[error("Couldn’t open the spending record: {0}")]
    Folder(#[from] std::io::Error),
    #[error("Couldn’t use the spending record: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("The spending record was made by a newer version of this app.")]
    TooNew,
}

/// Each one takes the database from the version before it to the next. Only ever add to the end.
const MIGRATIONS: &[&str] = &["CREATE TABLE expenses (
        id INTEGER PRIMARY KEY,
        at TEXT NOT NULL,
        cost_usd REAL,
        model TEXT NOT NULL,
        action TEXT NOT NULL
    ) STRICT;"];

/// The file is opened for each use, so a problem with it can clear up without a restart.
pub struct SpendingLog {
    path: PathBuf,
}

impl SpendingLog {
    /// The file and its folder are created when first needed.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn add(&self, expense: &Expense) -> Result<(), SpendingError> {
        self.open()?.execute(
            "INSERT INTO expenses (at, cost_usd, model, action) VALUES (?1, ?2, ?3, ?4)",
            params![expense.at, expense.cost, expense.model, expense.action],
        )?;
        Ok(())
    }

    /// Everything recorded, oldest first.
    pub fn expenses(&self) -> Result<Vec<Expense>, SpendingError> {
        let db = self.open()?;
        let mut query =
            db.prepare("SELECT at, cost_usd, model, action FROM expenses ORDER BY at, id")?;
        let rows = query.query_map([], |row| {
            Ok(Expense {
                at: row.get(0)?,
                cost: row.get(1)?,
                model: row.get(2)?,
                action: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn open(&self) -> Result<Connection, SpendingError> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut db = Connection::open(&self.path)?;
        // Takes the write lock first, so that two windows can't both create the table.
        let update = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: u32 = update.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let missing = MIGRATIONS
            .get(version as usize..)
            .ok_or(SpendingError::TooNew)?;
        for (migration, number) in missing.iter().zip(version + 1..) {
            update.execute_batch(migration)?;
            update.pragma_update(None, "user_version", number)?;
        }
        update.commit()?;
        Ok(db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expense(at: &str, cost: Option<f64>) -> Expense {
        Expense {
            at: at.parse().unwrap(),
            cost,
            model: "maker/model".into(),
            action: Action::Conversation.name().into(),
        }
    }

    #[test]
    fn keeps_expenses_after_reopening_in_order_of_time() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("not made yet").join("spending.sqlite");
        let later = expense("2026-12-24T10:00:00.250Z", Some(0.000011));
        let earlier = expense("2026-12-24T09:59:59Z", None);
        SpendingLog::new(&path).add(&later).unwrap();
        SpendingLog::new(&path).add(&earlier).unwrap();
        assert_eq!(
            SpendingLog::new(&path).expenses().unwrap(),
            [earlier, later]
        );
    }

    #[test]
    fn starts_empty() {
        let folder = tempfile::tempdir().unwrap();
        let log = SpendingLog::new(folder.path().join("spending.sqlite"));
        assert_eq!(log.expenses().unwrap(), []);
    }

    #[test]
    fn stores_times_in_utc() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("spending.sqlite");
        SpendingLog::new(&path)
            .add(&expense("2026-12-24T23:30:00-05:00", None))
            .unwrap();
        let stored: String = Connection::open(&path)
            .unwrap()
            .query_row("SELECT at FROM expenses", [], |row| row.get(0))
            .unwrap();
        assert!(stored.starts_with("2026-12-25"), "{stored}");
        assert!(stored.ends_with("+00:00"), "{stored}");
    }

    #[test]
    fn leaves_a_newer_file_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("spending.sqlite");
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "user_version", MIGRATIONS.len() as u32 + 1)
            .unwrap();
        let log = SpendingLog::new(&path);
        assert!(matches!(log.expenses(), Err(SpendingError::TooNew)));
    }

    #[test]
    fn many_at_once_are_all_kept() {
        let folder = tempfile::tempdir().unwrap();
        let log = SpendingLog::new(folder.path().join("spending.sqlite"));
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| log.add(&expense("2026-12-24T10:00:00Z", None)).unwrap());
            }
        });
        assert_eq!(log.expenses().unwrap().len(), 8);
    }
}
