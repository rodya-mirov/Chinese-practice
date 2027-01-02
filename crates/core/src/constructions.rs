//! Grammar that belongs to particular words but isn't one word, such as 一边…一边….
//!
//! The app's list is our own, because CC-CEDICT has none. It is in `constructions.json`, and fills
//! the table in the vocabulary, which everything else reads.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Construction {
    /// Saved in people's files, so it never changes and is never used for anything else.
    pub id: String,
    /// With a … for each gap.
    pub pattern: String,
    /// Of the pattern, with tone marks.
    pub pinyin: String,
    pub meaning: String,
    /// How it is used.
    pub note: String,
    pub example: String,
    pub translation: String,
}

static ALL: LazyLock<Vec<Construction>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("constructions.json"))
        .expect("the list is built in, and the tests read it")
});

impl Construction {
    /// The app's list, in the order in which they are best learned.
    pub fn all() -> &'static [Self] {
        &ALL
    }

    pub fn find(id: &str) -> Option<&'static Self> {
        ALL.iter().find(|construction| construction.id == id)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// Every id that was ever in the list. Only ever add to it, because people's files have them.
    const IDS: &[&str] = &[
        "yinwei-suoyi",
        "suiran-danshi",
        "yibian-yibian",
        "you-you",
        "yi-jiu",
        "ruguo-jiu",
        "yaoshi-jiu",
        "dehua-jiu",
        "xian-zai",
        "xian-ranhou",
        "cong-dao",
        "cong-kaishi",
        "shi-haishi",
        "shi-de",
        "tai-le",
        "kuaiyao-le",
        "yijing-le",
        "gen-yiyang",
        "xiang-yiyang",
        "meiyou-name",
        "yuelaiyue",
        "yue-yue",
        "budan-erqie",
        "chule-hai",
        "chule-dou",
        "zhiyao-jiu",
        "zhiyou-cai",
        "lian-dou",
        "yidianr-ye",
        "yige-yemei",
        "zaiye-bu-le",
        "haishi-ba",
        "bushi-jiushi",
        "bushi-ershi",
        "yaome-yaome",
        "youshihou-youshihou",
        "yihuir-yihuir",
        "yifangmian-lingyifangmian",
        "gang-jiu",
        "haimei-jiu",
        "dang-deshihou",
        "dui-ganxingqu",
        "dui-laishuo",
        "zai-kanlai",
        "na-laishuo",
        "jiran-jiu",
        "ji-you",
        "jiushi-ye",
        "jishi-ye",
        "napa-ye",
        "buguan-dou",
        "wulun-dou",
        "shenme-jiu-shenme",
        "yuqi-buru",
        "ningke-yebu",
        "fei-buke",
    ];
    /// Those of them that were dropped from the list on purpose.
    const DROPPED: &[&str] = &[];

    #[test]
    fn an_id_never_changes_and_is_never_used_again() {
        let listed: HashSet<_> = Construction::all().iter().map(|one| &*one.id).collect();
        let dropped: HashSet<_> = DROPPED.iter().copied().collect();
        let known: HashSet<_> = IDS.iter().copied().collect();
        assert!(listed.is_disjoint(&dropped));
        assert_eq!(&listed | &dropped, known);
    }

    #[test]
    fn every_entry_is_complete() {
        assert!((40..=60).contains(&Construction::all().len()));
        for construction in Construction::all() {
            let Construction {
                id,
                pattern,
                pinyin,
                meaning,
                note,
                example,
                translation,
            } = construction;
            for text in [id, pattern, pinyin, meaning, note, example, translation] {
                assert!(!text.is_empty() && text.trim() == text, "{id}: {text:?}");
            }
            assert!(id.chars().all(|c| c.is_ascii_lowercase() || c == '-'));
            let gaps = |text: &str| text.matches('…').count();
            assert!(gaps(pattern) > 0, "{id} has no gap");
            assert_eq!(gaps(pattern), gaps(pinyin), "{id}");
            assert!(example.ends_with(['。', '？']), "{id}");
        }
    }

    #[test]
    fn no_id_or_pattern_is_there_twice() {
        let all = Construction::all();
        let ids: HashSet<_> = all.iter().map(|construction| &construction.id).collect();
        let patterns: HashSet<_> = all.iter().map(|c| &c.pattern).collect();
        assert_eq!((ids.len(), patterns.len()), (all.len(), all.len()));
    }

    #[test]
    fn every_example_uses_its_construction() {
        for construction in Construction::all() {
            let mut rest = construction.example.as_str();
            for part in construction.pattern.split(['…', '，']) {
                let found = rest.split_once(part);
                rest = found
                    .unwrap_or_else(|| panic!("{}: {part}", construction.id))
                    .1;
            }
        }
    }
}
