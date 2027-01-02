//! Which constructions the user practises, and when each is up for review.

use std::collections::HashSet;

use chrono::{DateTime, TimeZone};
use rusqlite::{Connection, params};
use serde::Serialize;

use super::{Vocabulary, VocabularyError, graded_reviews, pick, read_settings};
use crate::Construction;
use crate::schedule::{Schedule, Scheduler};

/// A construction of the list, and where it stands now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedConstruction {
    #[serde(flatten)]
    pub construction: &'static Construction,
    /// Whether the user wants to practise it.
    pub chosen: bool,
    #[serde(flatten)]
    pub schedule: Schedule,
    /// Whether it is up for review: chosen, and new or due.
    pub up: bool,
}

/// The ids of those that the user wants to practise. This version of the app may not know them all.
pub(super) fn chosen(db: &Connection) -> Result<HashSet<String>, VocabularyError> {
    let mut query = db.prepare("SELECT construction FROM construction_choices WHERE chosen = 1")?;
    let chosen = query.query_map([], |row| row.get(0))?;
    Ok(chosen.collect::<Result<_, _>>()?)
}

impl Vocabulary {
    /// The whole list, in its order.
    pub fn constructions<Tz: TimeZone>(
        &self,
        now: &DateTime<Tz>,
    ) -> Result<Vec<ListedConstruction>, VocabularyError> {
        let db = self.open()?;
        let scheduler = Scheduler::new(read_settings(&db)?, now.timezone());
        let now = now.to_utc();
        let chosen = chosen(&db)?;
        let mut reviews = graded_reviews(&db, "construction_reviews", "construction")?;
        let all = Construction::all().iter();
        let listed = all.map(|construction| {
            let chosen = chosen.contains(&construction.id);
            let reviews = reviews.remove(&construction.id).unwrap_or_default();
            let schedule = scheduler.schedule(reviews, now);
            ListedConstruction {
                construction,
                chosen,
                up: chosen && schedule.due.is_none_or(|due| due <= now),
                schedule,
            }
        });
        Ok(listed.collect())
    }

    /// Sets whether the user wants to practise these. If anything fails, nothing is changed.
    pub fn choose_constructions(
        &self,
        ids: &[String],
        chosen: bool,
    ) -> Result<(), VocabularyError> {
        let mut db = self.open()?;
        let update = db.transaction()?;
        for id in ids {
            update.execute(
                "INSERT INTO construction_choices (construction, chosen) VALUES (?1, ?2)
                 ON CONFLICT (construction) DO UPDATE SET chosen = excluded.chosen",
                params![id, chosen],
            )?;
        }
        update.commit()?;
        Ok(())
    }

    /// A construction for a new story to practise, if the user has chosen any. It is picked as the
    /// words are: one that is up for review if there is any, and otherwise one at random.
    ///
    /// A failure is only logged, because a story without one is better than none.
    pub fn construction_for_story<Tz: TimeZone>(
        &self,
        now: &DateTime<Tz>,
    ) -> Option<&'static Construction> {
        let mut all = self.constructions(now).unwrap_or_else(|error| {
            log::warn!("The story has no construction to practise. {error}");
            Vec::new()
        });
        all.retain(|listed| listed.chosen);
        let picked = pick(all, 1, |listed| (listed.up, &listed.schedule));
        picked.first().map(|listed| listed.construction)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeDelta, Utc};

    use super::super::tests::temporary;
    use super::*;
    use crate::{CardId, Grade, SavedPractice};

    fn choose(vocabulary: &Vocabulary, ids: &[&str], chosen: bool) {
        let ids: Vec<_> = ids.iter().map(ToString::to_string).collect();
        vocabulary.choose_constructions(&ids, chosen).unwrap();
    }

    fn card(id: &str) -> CardId {
        CardId::Construction(id.into())
    }

    fn time(at: &str) -> DateTime<Utc> {
        at.parse().unwrap()
    }

    #[test]
    fn constructions_can_be_chosen_and_taken_out_again() {
        let (_folder, vocabulary) = temporary();
        let chosen = || {
            let all = vocabulary.constructions(&Utc::now()).unwrap();
            assert_eq!(all.len(), Construction::all().len());
            assert!(all.iter().all(|listed| listed.up == listed.chosen));
            let chosen = all.into_iter().filter(|listed| listed.chosen);
            chosen
                .map(|listed| &*listed.construction.id)
                .collect::<Vec<_>>()
        };
        assert!(chosen().is_empty());

        // One that this version doesn't know does no harm.
        let ids = ["jiushi-ye", "yibian-yibian", "from-a-newer-version"];
        choose(&vocabulary, &ids, true);
        // In the order of the list.
        assert_eq!(chosen(), ["yibian-yibian", "jiushi-ye"]);

        choose(&vocabulary, &ids[1..], false);
        assert_eq!(chosen(), ["jiushi-ye"]);
    }

    #[test]
    fn a_story_practises_the_most_urgent_construction() {
        let (_folder, vocabulary) = temporary();
        let now = time("2027-03-01T12:00:00Z");
        let next = || vocabulary.construction_for_story(&now).map(|c| &*c.id);
        assert_eq!(next(), None);

        let ids = ["you-you", "yi-jiu", "yue-yue", "jiushi-ye"];
        choose(&vocabulary, &ids, true);
        let grade = |id, grade, at| vocabulary.grade(&card(id), grade, 0, &time(at)).unwrap();
        // New ones come in the order of the list.
        assert_eq!(next(), Some("you-you"));
        grade("yue-yue", Grade::Easy, "2027-01-01T12:00:00Z");
        assert_eq!(next(), Some("yue-yue"));
        grade("jiushi-ye", Grade::Again, "2027-03-01T11:00:00Z");
        assert_eq!(next(), Some("jiushi-ye"));

        // With nothing up for review, each of them gets its turn.
        for id in ids {
            grade(id, Grade::Easy, "2027-03-01T11:30:00Z");
        }
        let picked: HashSet<_> = (0..200).map(|_| next().unwrap()).collect();
        assert_eq!(picked, HashSet::from(ids));
    }

    #[test]
    fn a_construction_is_drilled_with_the_words() {
        let (_folder, vocabulary) = temporary();
        vocabulary
            .add_words(&[super::super::tests::word("猫")])
            .unwrap();
        choose(&vocabulary, &["jiushi-ye"], true);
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
        let (word, construction) = (CardId::Word("猫".into()), card("jiushi-ye"));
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

        // One that was taken out isn't shown any more.
        let other = SavedPractice {
            started: now + TimeDelta::hours(1),
            ..practice.clone()
        };
        choose(&vocabulary, &["jiushi-ye"], false);
        assert_eq!(vocabulary.drill(&other, &now).unwrap().left, [word]);
    }
}
