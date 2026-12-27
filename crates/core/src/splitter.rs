//! Splits Chinese text into words.

use std::collections::{HashMap, HashSet};

use jieba_rs::Jieba;

use crate::cedict;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceKind {
    /// A Chinese word, or a character that isn't in the dictionary.
    Word,
    /// Anything else, such as punctuation, spaces, digits or English.
    Other,
}

/// Part of a text. Joining all of a text's pieces gives it back exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece<'a> {
    pub text: &'a str,
    pub kind: PieceKind,
}

/// Uses jieba, with CC-CEDICT's words and jieba's frequencies, so that a word it finds can also
/// be looked up.
pub struct Splitter {
    jieba: Jieba,
}

/// Words that begin with a measure word. After a number they aren't words: 两个人 is "two
/// people", not "two individuals".
const NOT_AFTER_NUMBER: &[&str] = &[
    "个人", "名人", "家人", "年前", "年后", "年来", "年间", "年中", "年内", "天后", "日前", "日后",
    "日内", "日来", "日间",
];

/// Words made of numerals that nothing is counted with, such as 万一, "in case".
const NOT_NUMBERS: &[&str] = &["万一", "多数", "半数", "多半", "一半"];

impl Splitter {
    /// Takes the text of CC-CEDICT and of jieba's dictionary.
    pub fn new(cedict: &str, jieba: &str) -> Self {
        let frequencies: HashMap<&str, usize> = jieba
            .lines()
            .filter_map(|line| {
                let mut fields = line.split(' ');
                Some((fields.next()?, fields.next()?.parse().ok()?))
            })
            .collect();
        let lowest = frequencies.values().copied().min().unwrap_or(1);
        let words: HashSet<&str> = cedict::words(cedict).collect();
        let mut jieba = Jieba::empty();
        for word in words {
            let frequency = frequencies.get(word).copied().unwrap_or(lowest);
            jieba.add_word(word, Some(frequency), None);
        }
        Self { jieba }
    }

    pub fn has_word(&self, word: &str) -> bool {
        self.jieba.has_word(word)
    }

    /// Adds a word that CC-CEDICT may not have. One that is there already stays as it is.
    pub fn add_word(&mut self, word: &str) {
        if !self.has_word(word) {
            // Without a frequency, jieba makes it just likely enough to be preferred to its parts,
            // however common those are.
            self.jieba.add_word(word, None, None);
        }
    }

    pub fn split<'a>(&self, text: &'a str) -> Vec<Piece<'a>> {
        // Without guessing at unlisted words, because it joins ones that don't belong together.
        let tokens = self.jieba.cut(text, false).into_iter().map(|t| t.word);
        let words = self.fix_numbers(text, tokens.collect());

        let mut pieces: Vec<Piece> = Vec::new();
        let mut end = 0;
        for word in words {
            let start = end;
            end += word.len();
            let kind = if word.contains(is_chinese) {
                PieceKind::Word
            } else {
                PieceKind::Other
            };
            match pieces.last_mut() {
                Some(last) if kind == PieceKind::Other && last.kind == kind => {
                    last.text = &text[start - last.text.len()..end];
                }
                _ => pieces.push(Piece { text: word, kind }),
            }
        }
        pieces
    }

    /// Corrects jieba's usual mistakes around numbers. `words` are the consecutive parts of `text`.
    fn fix_numbers<'a>(&self, text: &'a str, words: Vec<&'a str>) -> Vec<&'a str> {
        let mut fixed: Vec<&str> = Vec::with_capacity(words.len());
        let mut end = 0;
        for mut word in words {
            let mut start = end;
            end += word.len();

            if fixed.last() == Some(&"第") {
                // 第|一个 is 第一|个.
                let rest = word.trim_start_matches(is_numeral);
                let ordinal = &text[start - "第".len()..end - rest.len()];
                if ordinal != "第" && self.jieba.has_word(ordinal) {
                    fixed.pop();
                    fixed.push(ordinal);
                    if rest.is_empty() {
                        continue;
                    }
                    word = rest;
                    start = end - rest.len();
                }
            }

            let previous = fixed.last().copied().unwrap_or("");
            // Joins the first `length` bytes of `word` to the previous one, if that is a word.
            let joined = |length: usize| {
                let joined = &text[start - previous.len()..start + length];
                self.jieba.has_word(joined).then_some(joined)
            };

            // People often put spaces around digits, as in "10 年前".
            let before_spaces = fixed
                .iter()
                .rev()
                .find(|word| !word.trim_matches(' ').is_empty());
            let after_number =
                before_spaces.is_some_and(|word| is_number(word.trim_start_matches('第')));

            if NOT_AFTER_NUMBER.contains(&word) && after_number {
                // 两|个人 is 两|个|人, and 几|个人 is 几个|人.
                let measure = word.chars().next().map_or(0, char::len_utf8);
                if let Some(joined) = joined(measure) {
                    fixed.pop();
                    fixed.push(joined);
                } else {
                    fixed.push(&word[..measure]);
                }
                fixed.push(&word[measure..]);
                continue;
            } else if word == "钟" && previous == "十分" {
                // 十分|钟 is 十|分钟, and 二|十分|钟 is 二十|分钟.
                fixed.pop();
                let ten = start - "十分".len();
                let tens = fixed
                    .last()
                    .map(|tens| &text[ten - tens.len()..ten + "十".len()])
                    .filter(|tens| is_number(tens) && self.jieba.has_word(tens));
                if tens.is_some() {
                    fixed.pop();
                }
                fixed.push(tens.unwrap_or("十"));
                fixed.push(&text[ten + "十".len()..end]);
                continue;
            }
            fixed.push(word);
        }
        fixed
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_numeral) && !NOT_NUMBERS.contains(&text)
}

fn is_numeral(c: char) -> bool {
    "〇零一二两三四五六七八九十百千万亿几半多数".contains(c)
        || c.is_ascii_digit()
        || ('０'..='９').contains(&c)
}

/// Whether this is a Chinese character, not counting punctuation.
pub(crate) fn is_chinese(c: char) -> bool {
    matches!(c,
        '〇'
        | '\u{3400}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        // The rare ones, which have two planes to themselves.
        | '\u{20000}'..='\u{3FFFF}')
}

#[cfg(test)]
mod tests;
