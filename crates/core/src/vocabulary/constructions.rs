//! The constructions in the vocabulary, and when each is up for review.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, TimeZone};
use rusqlite::{Connection, Row, TransactionBehavior, params};
use serde::Serialize;

use super::{
    Group, Listed, Outlook, ReviewOrder, Vocabulary, VocabularyError, graded_reviews, matching,
    pick, read_settings,
};
use crate::Construction;
use crate::schedule::{Schedule, Scheduler};

/// A construction, and where it stands now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedConstruction {
    #[serde(flatten)]
    pub construction: Construction,
    /// The user doesn't want to practise it.
    pub ignored: bool,
    #[serde(flatten)]
    pub schedule: Schedule,
    /// Whether it is up for review: new or due, and not ignored.
    pub up: bool,
}

impl Listed for ListedConstruction {
    fn ignored(&self) -> bool {
        self.ignored
    }

    fn up(&self) -> bool {
        self.up
    }

    fn schedule(&self) -> &Schedule {
        &self.schedule
    }
}

const CONSTRUCTION: &str = "construction, pattern, pinyin, meaning, note, example, translation";

fn read(row: &Row) -> rusqlite::Result<Construction> {
    Ok(Construction {
        id: row.get(0)?,
        pattern: row.get(1)?,
        pinyin: row.get(2)?,
        meaning: row.get(3)?,
        note: row.get(4)?,
        example: row.get(5)?,
        translation: row.get(6)?,
    })
}

/// Makes the rows that came from the app's list like the list is now: new ones are added, others get
/// its wording, and those that it has no longer are removed. Whether one is ignored stays as it is,
/// unless it is removed and comes back later. Its reviews stay in any case. Rows that didn't come
/// from the list are left alone.
pub(super) fn update(db: &mut Connection) -> Result<(), VocabularyError> {
    if is_current(db)? {
        return Ok(());
    }
    // Takes the write lock first, so that two windows take turns.
    let update = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let all = Construction::all();
    for id in built_in(&update)?.into_keys() {
        if all.iter().all(|construction| construction.id != id) {
            let sql = "DELETE FROM constructions WHERE construction = ?1";
            update.execute(sql, [id])?;
        }
    }
    for construction in all {
        save(&update, construction, true)?;
    }
    update.commit()?;
    Ok(())
}

fn is_current(db: &Connection) -> Result<bool, VocabularyError> {
    let saved = built_in(db)?;
    // One of the user's own with the same id stays as it is.
    let own = "SELECT count(*) FROM constructions WHERE construction = ?1 AND built_in = 0";
    for construction in Construction::all() {
        if saved.get(&construction.id) != Some(construction)
            && db.query_row(own, [&construction.id], |row| row.get::<_, u32>(0))? == 0
        {
            return Ok(false);
        }
    }
    Ok(saved.keys().all(|id| Construction::find(id).is_some()))
}

/// Those that came from the app's list, by their ids.
fn built_in(db: &Connection) -> Result<HashMap<String, Construction>, VocabularyError> {
    let sql = format!("SELECT {CONSTRUCTION} FROM constructions WHERE built_in = 1");
    let mut query = db.prepare(&sql)?;
    let saved = query.query_map([], read)?;
    let saved = saved.map(|one| one.map(|one| (one.id.clone(), one)));
    Ok(saved.collect::<Result<_, _>>()?)
}

/// Adds a construction, or changes its text. A built-in one never replaces one of the user's own.
fn save(
    db: &Connection,
    construction: &Construction,
    built_in: bool,
) -> Result<(), VocabularyError> {
    let Construction {
        id,
        pattern,
        pinyin,
        meaning,
        note,
        example,
        translation,
    } = construction;
    db.execute(
        "INSERT INTO constructions
             (construction, pattern, pinyin, meaning, note, example, translation, built_in)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (construction) DO UPDATE SET
             pattern = excluded.pattern, pinyin = excluded.pinyin, meaning = excluded.meaning,
             note = excluded.note, example = excluded.example, translation = excluded.translation
         WHERE built_in = excluded.built_in",
        params![
            id,
            pattern,
            pinyin,
            meaning,
            note,
            example,
            translation,
            built_in
        ],
    )?;
    Ok(())
}

impl Vocabulary {
    /// Every construction, in the order they were added.
    pub fn constructions<Tz: TimeZone>(
        &self,
        now: &DateTime<Tz>,
    ) -> Result<Vec<ListedConstruction>, VocabularyError> {
        Ok(self.constructions_today(now)?.1)
    }

    /// The same, with the scheduler's day that it is now.
    fn constructions_today<Tz: TimeZone>(
        &self,
        now: &DateTime<Tz>,
    ) -> Result<(NaiveDate, Vec<ListedConstruction>), VocabularyError> {
        let db = self.open()?;
        let scheduler = Scheduler::new(read_settings(&db)?, now.timezone());
        let now = now.to_utc();
        let mut reviews = graded_reviews(&db, "construction_reviews", "construction")?;
        let sql = format!("SELECT {CONSTRUCTION}, ignored FROM constructions ORDER BY id");
        let mut query = db.prepare(&sql)?;
        let all = query.query_map([], |row| Ok((read(row)?, row.get(7)?)))?;
        let all = all.map(|one| {
            let (construction, ignored): (_, bool) = one?;
            let reviews = reviews.remove(&construction.id).unwrap_or_default();
            let schedule = scheduler.schedule(reviews, now);
            Ok(ListedConstruction {
                construction,
                ignored,
                up: !ignored && schedule.due.is_none_or(|due| due <= now),
                schedule,
            })
        });
        let all = all.collect::<Result<_, VocabularyError>>()?;
        Ok((scheduler.day(now), all))
    }

    /// The same as [`Self::search`], for constructions.
    pub fn search_constructions<Tz: TimeZone>(
        &self,
        query: &str,
        group: Option<Group>,
        order: Option<ReviewOrder>,
        now: &DateTime<Tz>,
    ) -> Result<Vec<ListedConstruction>, VocabularyError> {
        let (today, all) = self.constructions_today(now)?;
        Ok(matching(all, query, group, order, today))
    }

    /// How many constructions are new, due and coming up.
    pub fn construction_outlook<Tz: TimeZone>(
        &self,
        now: &DateTime<Tz>,
    ) -> Result<Outlook, VocabularyError> {
        let (today, all) = self.constructions_today(now)?;
        Ok(Outlook::new(&all, today))
    }

    /// Sets whether the user wants to leave these out of practice. Returns the ids of those that
    /// this changed. If anything fails, nothing is changed.
    pub fn ignore_constructions(
        &self,
        ids: &[String],
        ignored: bool,
    ) -> Result<Vec<String>, VocabularyError> {
        let mut db = self.open()?;
        let update = db.transaction()?;
        let mut changed = Vec::new();
        for id in ids {
            let sql = "UPDATE constructions SET ignored = ?2
                       WHERE construction = ?1 AND ignored <> ?2";
            if update.execute(sql, params![id, ignored])? > 0 {
                changed.push(id.clone());
            }
        }
        update.commit()?;
        Ok(changed)
    }

    /// A construction for a new story to practise. It is picked as the words are: one that is up for
    /// review if there is any, and otherwise one at random.
    ///
    /// A failure is only logged, because a story without one is better than none.
    pub fn construction_for_story<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> Option<Construction> {
        let mut all = self.constructions(now).unwrap_or_else(|error| {
            log::warn!("The story has no construction to practise. {error}");
            Vec::new()
        });
        all.retain(|listed| !listed.ignored);
        let picked = pick(all, 1).pop();
        picked.map(|listed| listed.construction)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::HashSet;

    use chrono::{TimeDelta, Utc};

    use super::super::tests::{temporary, word};
    use super::*;
    use crate::{CardId, Grade, SavedPractice};

    fn ignore(vocabulary: &Vocabulary, ids: &[&str], ignored: bool) -> Vec<String> {
        let ids: Vec<_> = ids.iter().map(ToString::to_string).collect();
        vocabulary.ignore_constructions(&ids, ignored).unwrap()
    }

    /// Ignores all but these.
    fn keep(vocabulary: &Vocabulary, ids: &[&str]) {
        let all = Construction::all().iter().map(|one| &*one.id);
        let others: Vec<_> = all.filter(|id| !ids.contains(id)).collect();
        ignore(vocabulary, &others, true);
    }

    fn card(id: &str) -> CardId {
        CardId::Construction(id.into())
    }

    fn time(at: &str) -> DateTime<Utc> {
        at.parse().unwrap()
    }

    /// One that isn't in the app's list.
    pub fn add_own(vocabulary: &Vocabulary, construction: &Construction) {
        save(&vocabulary.open().unwrap(), construction, false).unwrap();
    }

    pub fn own() -> Construction {
        Construction {
            id: "mine".into(),
            pattern: "猫…狗…".into(),
            pinyin: "māo … gǒu …".into(),
            meaning: "cat…, dog…".into(),
            note: "A note.".into(),
            example: "猫来，狗去。".into(),
            translation: "The cat comes, the dog goes.".into(),
        }
    }

    fn all(vocabulary: &Vocabulary) -> Vec<Construction> {
        let all = vocabulary.constructions(&Utc::now()).unwrap().into_iter();
        all.map(|listed| listed.construction).collect()
    }

    #[test]
    fn a_new_vocabulary_has_the_whole_list_to_practise() {
        let (_folder, vocabulary) = temporary();
        assert_eq!(all(&vocabulary), Construction::all());
        let listed = vocabulary.constructions(&Utc::now()).unwrap();
        assert!(listed.iter().all(|one| one.up && !one.ignored));
    }

    #[test]
    fn the_rows_follow_the_list_except_the_users_own() {
        let (_folder, vocabulary) = temporary();
        add_own(&vocabulary, &own());
        ignore(&vocabulary, &["jiushi-ye"], true);
        let review = vocabulary.grade(&card("jiushi-ye"), Grade::Good, 0, &Utc::now());
        // As if the list had been different before.
        let db = Connection::open(&vocabulary.path).unwrap();
        db.execute_batch(
            "UPDATE constructions SET meaning = 'old' WHERE construction = 'jiushi-ye';
             DELETE FROM constructions WHERE construction = 'yue-yue';
             INSERT INTO constructions
                 (construction, pattern, pinyin, meaning, note, example, translation, built_in)
             VALUES ('dropped', '旧…', 'jiù …', '', '', '', '', 1);",
        )
        .unwrap();

        let now = all(&vocabulary);
        assert_eq!(now.len(), Construction::all().len() + 1);
        for construction in Construction::all().iter().chain([&own()]) {
            assert!(now.contains(construction), "{}", construction.id);
        }
        let listed = vocabulary.constructions(&Utc::now()).unwrap();
        let ignored = listed.iter().filter(|one| one.ignored);
        let ignored: Vec<_> = ignored.map(|one| &*one.construction.id).collect();
        assert_eq!(ignored, ["jiushi-ye"]);
        let reviews = vocabulary.reviews(&card("jiushi-ye")).unwrap();
        assert_eq!(reviews[0].id, review.unwrap());
    }

    #[test]
    fn a_later_list_never_replaces_one_of_the_users_own() {
        let (_folder, vocabulary) = temporary();
        vocabulary.prepare();
        let db = Connection::open(&vocabulary.path).unwrap();
        let sql = "UPDATE constructions SET built_in = 0, meaning = 'mine'
                   WHERE construction = 'yue-yue'";
        db.execute(sql, []).unwrap();
        // Something else changes, so that everything is written.
        db.execute(
            "DELETE FROM constructions WHERE construction = 'you-you'",
            [],
        )
        .unwrap();
        let now = all(&vocabulary);
        assert_eq!(now.len(), Construction::all().len());
        let mine = now.iter().find(|one| one.id == "yue-yue").unwrap();
        assert_eq!(mine.meaning, "mine");
        // And then there is nothing left to write each time.
        assert!(is_current(&db).unwrap());
    }

    #[test]
    fn ignoring_says_what_it_changed() {
        let (_folder, vocabulary) = temporary();
        let ids = ["jiushi-ye", "yue-yue", "from-a-newer-version"];
        assert_eq!(ignore(&vocabulary, &ids[..1], true), ids[..1]);
        assert_eq!(ignore(&vocabulary, &ids, true), ids[1..2]);
        assert_eq!(ignore(&vocabulary, &ids, false), ids[..2]);
    }

    #[test]
    fn constructions_are_found_as_words_are() {
        let (_folder, vocabulary) = temporary();
        let now = Utc::now();
        let find = |query: &str, group, order| {
            let found = vocabulary.search_constructions(query, group, order, &now);
            let found = found.unwrap().into_iter();
            found.map(|one| one.construction.id).collect::<Vec<_>>()
        };
        assert_eq!(find("", None, None).len(), Construction::all().len());
        // With or without the gaps, which can be typed as dots.
        for query in [
            "一边…一边…",
            "一边一边",
            "一边...一边",
            "一边……一边……",
            "一边 一边",
            "yibianyibian",
            "yībiān yībiān",
            "yi bian ... yi bian",
            "yibian……yibian",
        ] {
            assert_eq!(find(query, None, None), ["yibian-yibian"], "{query}");
        }
        assert_eq!(find("的话,就", None, None).len(), 1);
        for query in ["because...", "because…", "because……"] {
            assert_eq!(find(query, None, None), ["yinwei-suoyi"], "{query}");
        }
        assert_eq!(find("either... or", None, None).len(), 2);
        assert!(find("while", None, None).contains(&"yibian-yibian".to_string()));
        assert!(find("education", None, None).is_empty());

        vocabulary
            .grade(&card("jiushi-ye"), Grade::Easy, 0, &now)
            .unwrap();
        ignore(&vocabulary, &["yue-yue"], true);
        let latest = find("", None, Some(ReviewOrder::Latest));
        assert_eq!(latest.first().unwrap(), "jiushi-ye");
        assert_eq!(latest.last().unwrap(), "yue-yue");
        assert_eq!(find("", Some(Group::Later), None), ["jiushi-ye"]);
        let outlook = vocabulary.construction_outlook(&now).unwrap();
        assert_eq!(outlook.new, Construction::all().len() - 2);
        assert_eq!((outlook.due, outlook.week, outlook.later), (0, 0, 1));
    }

    #[test]
    fn a_story_practises_the_most_urgent_construction() {
        let (_folder, vocabulary) = temporary();
        let now = time("2027-03-01T12:00:00Z");
        let next = || vocabulary.construction_for_story(&now).map(|c| c.id);
        let ids = ["you-you", "yi-jiu", "yue-yue", "jiushi-ye"];
        keep(&vocabulary, &[]);
        assert_eq!(next(), None);
        ignore(&vocabulary, &ids, false);
        let grade = |id, grade, at| vocabulary.grade(&card(id), grade, 0, &time(at)).unwrap();
        // New ones come in the order of the list.
        assert_eq!(next(), Some("you-you".into()));
        grade("yue-yue", Grade::Easy, "2027-01-01T12:00:00Z");
        assert_eq!(next(), Some("yue-yue".into()));
        grade("jiushi-ye", Grade::Again, "2027-03-01T11:00:00Z");
        assert_eq!(next(), Some("jiushi-ye".into()));

        // With nothing up for review, each of them gets its turn.
        for id in ids {
            grade(id, Grade::Easy, "2027-03-01T11:30:00Z");
        }
        let picked: HashSet<_> = (0..200).map(|_| next().unwrap()).collect();
        assert_eq!(picked, HashSet::from(ids.map(String::from)));
    }

    #[test]
    fn a_construction_is_drilled_with_the_words() {
        let (_folder, vocabulary) = temporary();
        vocabulary.add_words(&[word("猫")]).unwrap();
        let now = time("2027-01-01T12:00:00Z");
        let practice = SavedPractice {
            started: now,
            cards: vec!["猫".into()],
            construction: Some("jiushi-ye".into()),
            ..SavedPractice::default()
        };
        let left = || {
            let drill = vocabulary.drill(&practice, &now).unwrap();
            (drill.left, drill.done)
        };
        let (word, construction) = (CardId::word("猫"), card("jiushi-ye"));
        let both = vec![construction.clone(), word.clone()];
        assert_eq!(left(), (both.clone(), 0));

        // The same rules as for a word, and it can be undone.
        let grade = |grade, minute| {
            let at = now + TimeDelta::minutes(minute);
            vocabulary.grade(&construction, grade, 0, &at).unwrap()
        };
        let review = grade(Grade::Good, 1);
        assert_eq!(left(), (vec![word.clone(), construction.clone()], 0));
        vocabulary.undo(review).unwrap();
        assert_eq!(left(), (both, 0));
        grade(Grade::Good, 2);
        grade(Grade::Good, 3);
        assert_eq!(left(), (vec![word.clone()], 1));
        // The words' reviews are left alone.
        assert!(vocabulary.reviews(&word).unwrap().is_empty());
        assert_eq!(vocabulary.reviews(&construction).unwrap().len(), 2);

        // One that is ignored isn't shown any more.
        let other = SavedPractice {
            started: now + TimeDelta::hours(1),
            ..practice.clone()
        };
        ignore(&vocabulary, &["jiushi-ye"], true);
        assert_eq!(vocabulary.drill(&other, &now).unwrap().left, [word]);
    }
}
