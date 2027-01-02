//! Finds words and constructions by their characters, pinyin or meaning.

use std::borrow::Cow;

use super::{ListedConstruction, ScheduledWord, Word};
use crate::pinyin::without_tones;

/// What can be searched for.
pub(super) trait Searched {
    /// The ways to write it.
    fn forms(&self) -> [Cow<'_, str>; 2];
    fn pinyin(&self) -> &str;
    fn meaning(&self) -> &str;
}

/// The words that match, with exact matches first. Otherwise they stay in the order they were in.
/// A blank query matches everything.
pub(super) fn search<W: Searched>(words: Vec<W>, query: &str) -> Vec<W> {
    if query.trim().is_empty() {
        return words;
    }
    let query = Query::new(query);
    let mut found: Vec<_> = words
        .into_iter()
        .filter_map(|word| Some((query.compare(&word)?, word)))
        .collect();
    found.sort_by_key(|(closeness, _)| *closeness);
    found.into_iter().map(|(_, word)| word).collect()
}

impl Searched for Word {
    fn forms(&self) -> [Cow<'_, str>; 2] {
        [(&self.simplified).into(), (&self.traditional).into()]
    }

    fn pinyin(&self) -> &str {
        &self.pinyin
    }

    fn meaning(&self) -> &str {
        &self.meaning
    }
}

impl Searched for ScheduledWord {
    fn forms(&self) -> [Cow<'_, str>; 2] {
        self.word.forms()
    }

    fn pinyin(&self) -> &str {
        &self.word.pinyin
    }

    fn meaning(&self) -> &str {
        &self.word.meaning
    }
}

/// The gaps don't have to be typed.
impl Searched for ListedConstruction {
    fn forms(&self) -> [Cow<'_, str>; 2] {
        let pattern = &self.construction.pattern;
        [pattern.into(), pattern.replace(['…', '，'], "").into()]
    }

    fn pinyin(&self) -> &str {
        &self.construction.pinyin
    }

    fn meaning(&self) -> &str {
        &self.construction.meaning
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Closeness {
    Exact,
    Partial,
}

struct Query {
    /// Trimmed and in lowercase.
    text: String,
    /// The same with the sign for a gap, which can be typed as three dots or doubled.
    signed: String,
    /// The same without the gaps of a construction, however they are typed. Empty if it isn't in
    /// characters.
    joined: String,
    /// Only its letters. Empty if there is something in it that pinyin never has.
    pinyin: String,
    /// Whether it says which tones it wants.
    tones: bool,
}

impl Query {
    fn new(query: &str) -> Self {
        let text = query.trim().to_lowercase();
        let signed = text.replace("...", "…").replace("……", "…");
        let tones = without_tones(&text) != text;
        // Such as xi'an or er-hua.
        let separator = |c: char| c.is_whitespace() || "'’-".contains(c);
        let latin = |c: char| c.is_ascii_alphabetic() || !c.is_ascii() && !is_chinese(c);
        let pinyin = if signed.chars().all(|c| latin(c) || separator(c)) {
            letters(&signed, tones)
        } else {
            String::new()
        };
        let gap = |c: char| c.is_whitespace() || "….·，,、".contains(c);
        let joined = if text.contains(is_chinese) {
            text.chars().filter(|c| !gap(*c)).collect()
        } else {
            String::new()
        };
        Self {
            text,
            signed,
            joined,
            pinyin,
            tones,
        }
    }

    /// `None` if the word doesn't match.
    fn compare(&self, word: &impl Searched) -> Option<Closeness> {
        [
            self.compare_characters(word),
            self.compare_pinyin(word),
            self.compare_meaning(word),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn compare_characters(&self, word: &impl Searched) -> Option<Closeness> {
        let forms = word.forms();
        let forms = forms.map(|form| form.to_lowercase());
        let queries = [&self.text, &self.signed, &self.joined].into_iter();
        let mut queries = queries.filter(|query| !query.is_empty());
        if queries.clone().any(|query| forms.contains(query)) {
            return Some(Closeness::Exact);
        }
        // Letters, as in 卡拉OK, are found too.
        let part = queries.any(|query| forms.iter().any(|form| form.contains(query.as_str())));
        part.then_some(Closeness::Partial)
    }

    /// The start of any syllable can match, so that "zi" finds hái zi but "ai" doesn't.
    fn compare_pinyin(&self, word: &impl Searched) -> Option<Closeness> {
        if self.pinyin.is_empty() {
            return None;
        }
        let mut closest = None;
        // A word with several readings has all of them here.
        for reading in word.pinyin().to_lowercase().split('/') {
            let syllables: Vec<_> = reading
                .split_whitespace()
                .map(|syllable| letters(syllable, self.tones))
                .collect();
            if syllables.concat() == self.pinyin {
                return Some(Closeness::Exact);
            }
            if (0..syllables.len()).any(|i| syllables[i..].concat().starts_with(&self.pinyin)) {
                closest = Some(Closeness::Partial);
            }
        }
        closest
    }

    /// The start of any word can match, so that "cat" finds "cat food" but not "education".
    fn compare_meaning(&self, word: &impl Searched) -> Option<Closeness> {
        let meaning = word.meaning().to_lowercase();
        let queries = [self.text.as_str(), &self.signed];
        let exact = |definition: &str| {
            let definition = definition.trim();
            let verb = definition.strip_prefix("to ");
            queries.contains(&definition) || verb.is_some_and(|verb| queries.contains(&verb))
        };
        if meaning.split(';').any(exact) {
            return Some(Closeness::Exact);
        }
        let starts_word = |(at, _): (usize, &str)| {
            let before = meaning[..at].chars().next_back();
            !before.is_some_and(char::is_alphanumeric)
        };
        let mut part = queries
            .iter()
            .flat_map(|query| meaning.match_indices(query));
        let part = part.any(starts_word);
        part.then_some(Closeness::Partial)
    }
}

/// Without anything between the syllables. ü can be typed as u or v.
fn letters(pinyin: &str, tones: bool) -> String {
    let pinyin = if tones {
        pinyin.into()
    } else {
        without_tones(pinyin)
    };
    let plain = pinyin.chars().filter(|c| !" '’-,·…".contains(*c));
    plain
        .map(|c| if matches!(c, 'ü' | 'v') { 'u' } else { c })
        .collect()
}

fn is_chinese(c: char) -> bool {
    ('\u{2E80}'..='\u{9FFF}').contains(&c) || c >= '\u{F900}'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(simplified: &str, traditional: &str, pinyin: &str, meaning: &str) -> Word {
        Word {
            simplified: simplified.into(),
            traditional: traditional.into(),
            pinyin: pinyin.into(),
            meaning: meaning.into(),
            ignored: false,
        }
    }

    fn find(query: &str) -> Vec<String> {
        let words = vec![
            word("教育", "教育", "jiào yù", "education; to educate"),
            word("孩子", "孩子", "hái zi", "child"),
            word("子", "子", "zǐ", "son; seed"),
            word("长", "長", "cháng / zhǎng", "long; to grow"),
            word("女儿", "女兒", "nǚ ér", "daughter"),
            word("猫粮", "貓糧", "māo liáng", "cat food"),
            word("猫", "貓", "māo", "cat"),
            word("看", "看", "kàn", "to look at; to see"),
            word("卡拉OK", "卡拉OK", "kǎ lā O K", "karaoke"),
        ];
        let found = search(words, query).into_iter();
        found.map(|word| word.simplified).collect()
    }

    #[test]
    fn a_blank_query_finds_everything_in_order() {
        assert_eq!(find(" \u{3000}").len(), 9);
        assert_eq!(find("")[..2], ["教育", "孩子"]);
    }

    #[test]
    fn a_blank_query_keeps_the_order_of_incomplete_words_too() {
        let words = vec![word("一", "一", "yī", "one"), word("二", "", "", "")];
        assert_eq!(search(words.clone(), " "), words);
    }

    #[test]
    fn finds_characters_of_either_kind() {
        assert_eq!(find("子"), ["子", "孩子"]);
        assert_eq!(find("貓"), ["猫", "猫粮"]);
        assert_eq!(find("拉ok"), ["卡拉OK"]);
        assert!(find("狗").is_empty());
    }

    #[test]
    fn finds_pinyin_from_the_start_of_a_syllable() {
        for query in ["haizi", "hai zi", "Hai'zi", "háizi", "hái zi", "hai"] {
            assert_eq!(find(query), ["孩子"], "{query}");
        }
        assert_eq!(find("zi"), ["子", "孩子"]);
        assert_eq!(find("zǐ"), ["子"]);
        assert_eq!(find("zhang"), ["长"]);
        for query in ["nüer", "nver", "nuer", "nǚér"] {
            assert_eq!(find(query), ["女儿"], "{query}");
        }
        assert!(find("ai").is_empty());
        assert!(find("hǎizi").is_empty());
    }

    #[test]
    fn finds_meanings_from_the_start_of_a_word() {
        assert_eq!(find("cat"), ["猫", "猫粮"]);
        assert_eq!(find("Cat Food"), ["猫粮"]);
        assert_eq!(find("see"), ["看", "子"]);
        assert_eq!(find("to see"), ["看"]);
        assert!(find("(").is_empty());
    }
}
