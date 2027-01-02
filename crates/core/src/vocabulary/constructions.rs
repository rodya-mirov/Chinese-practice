//! Which constructions the user practises.

use std::collections::HashSet;

use rusqlite::params;
use serde::Serialize;

use super::{Vocabulary, VocabularyError};
use crate::Construction;

/// A construction of the list, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListedConstruction {
    #[serde(flatten)]
    pub construction: &'static Construction,
    /// Whether the user wants to practise it.
    pub chosen: bool,
}

impl Vocabulary {
    /// The whole list, in its order.
    pub fn constructions(&self) -> Result<Vec<ListedConstruction>, VocabularyError> {
        let db = self.open()?;
        let mut query =
            db.prepare("SELECT construction FROM construction_choices WHERE chosen = 1")?;
        let chosen = query.query_map([], |row| row.get(0))?;
        // It can have ones that this version of the app doesn't know.
        let chosen: HashSet<String> = chosen.collect::<Result<_, _>>()?;
        let all = Construction::all().iter();
        let listed = all.map(|construction| ListedConstruction {
            construction,
            chosen: chosen.contains(&construction.id),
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
}

impl Vocabulary {
    /// A construction for a new story to practise, if the user has chosen any.
    ///
    /// A failure is only logged, because a story without one is better than none.
    pub fn construction_for_story(&self) -> Option<&'static Construction> {
        let all = self.constructions().unwrap_or_else(|error| {
            log::warn!("The story has no construction to practise. {error}");
            Vec::new()
        });
        let chosen: Vec<_> = all.into_iter().filter(|listed| listed.chosen).collect();
        fastrand::choice(chosen).map(|listed| listed.construction)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::temporary;
    use super::*;

    fn chosen(vocabulary: &Vocabulary) -> Vec<&'static str> {
        let all = vocabulary.constructions().unwrap().into_iter();
        let chosen = all.filter(|listed| listed.chosen);
        chosen.map(|listed| &*listed.construction.id).collect()
    }

    #[test]
    fn constructions_can_be_chosen_and_taken_out_again() {
        let (_folder, vocabulary) = temporary();
        let all = vocabulary.constructions().unwrap();
        assert_eq!(all.len(), Construction::all().len());
        assert!(chosen(&vocabulary).is_empty());

        // One that this version doesn't know does no harm.
        let ids = ["jiushi-ye", "yibian-yibian", "from-a-newer-version"].map(String::from);
        vocabulary.choose_constructions(&ids, true).unwrap();
        // In the order of the list.
        assert_eq!(chosen(&vocabulary), ["yibian-yibian", "jiushi-ye"]);

        vocabulary.choose_constructions(&ids[1..], false).unwrap();
        assert_eq!(chosen(&vocabulary), ["jiushi-ye"]);
    }

    #[test]
    fn a_story_practises_one_of_the_chosen_constructions() {
        let (_folder, vocabulary) = temporary();
        assert_eq!(vocabulary.construction_for_story(), None);
        let ids = ["jiushi-ye", "yibian-yibian"].map(String::from);
        vocabulary.choose_constructions(&ids, true).unwrap();
        let picked = (0..100).map(|_| vocabulary.construction_for_story().unwrap());
        let picked: HashSet<_> = picked.map(|construction| &*construction.id).collect();
        assert_eq!(picked, HashSet::from(["jiushi-ye", "yibian-yibian"]));
    }
}
