//! Turns pinyin with numbers for tones into pinyin with tone marks.

/// One for each tone, for a letter that has no marked form.
const SEPARATE_MARKS: [char; 4] = ['\u{304}', '\u{301}', '\u{30C}', '\u{300}'];

/// Such as `nu:3 er2` into `nǚ ér`. Anything that isn't a syllable with a tone is left alone.
pub(crate) fn with_marks(numbered: &str) -> String {
    // Some of CC-CEDICT's definitions have spaces around the colon of `nu:3`.
    let numbered = spaced(&numbered.replace("u : ", "u:"));
    let syllables: Vec<_> = numbered.split(' ').map(syllable).collect();
    syllables.join(" ")
}

/// Some of CC-CEDICT's pinyin has no spaces, such as `qi3lai2`. This adds them after each tone.
fn spaced(numbered: &str) -> String {
    let mut spaced = String::with_capacity(numbered.len());
    let mut before = [' '; 2];
    for c in numbered.chars() {
        if c.is_ascii_alphabetic()
            && ('1'..='5').contains(&before[1])
            && (before[0].is_ascii_lowercase() || before[0] == ':')
        {
            spaced.push(' ');
        }
        spaced.push(c);
        before = [before[1], c];
    }
    spaced
}

fn syllable(numbered: &str) -> String {
    let Some(tone @ b'1'..=b'5') = numbered.bytes().last() else {
        return numbered.into();
    };
    let plain = &numbered[..numbered.len() - 1];
    if plain.is_empty() || !plain.chars().all(|c| c.is_ascii_alphabetic() || c == ':') {
        return numbered.into();
    }
    let mut letters: Vec<char> = plain
        .replace("u:", "ü")
        .replace("U:", "Ü")
        .chars()
        .collect();
    if tone == b'5' {
        return letters.into_iter().collect();
    }
    let tone = usize::from(tone - b'1');
    let marked = marked_letter(&letters);
    match marked_vowel(letters[marked], tone) {
        Some(vowel) => letters[marked] = vowel,
        // The few syllables without a vowel, such as `hm`, need a separate mark.
        None => letters.insert(marked + 1, SEPARATE_MARKS[tone]),
    }
    letters.into_iter().collect()
}

/// Which letter gets the mark: a or e, or else the o of ou, or else the last vowel.
fn marked_letter(letters: &[char]) -> usize {
    let lower: Vec<char> = letters.iter().flat_map(|c| c.to_lowercase()).collect();
    lower
        .iter()
        .position(|c| matches!(c, 'a' | 'e'))
        .or_else(|| lower.windows(2).position(|pair| pair == ['o', 'u']))
        .or_else(|| lower.iter().rposition(|c| "iouü".contains(*c)))
        .or_else(|| lower.iter().position(|c| matches!(c, 'm' | 'n')))
        .unwrap_or(0)
}

fn marked_vowel(vowel: char, tone: usize) -> Option<char> {
    let marked = match vowel {
        'a' => "āáǎà",
        'e' => "ēéěè",
        'i' => "īíǐì",
        'o' => "ōóǒò",
        'u' => "ūúǔù",
        'ü' => "ǖǘǚǜ",
        'A' => "ĀÁǍÀ",
        'E' => "ĒÉĚÈ",
        'I' => "ĪÍǏÌ",
        'O' => "ŌÓǑÒ",
        'U' => "ŪÚǓÙ",
        'Ü' => "ǕǗǙǛ",
        _ => return None,
    };
    marked.chars().nth(tone)
}

/// Such as `nǚ ér` into `nü er`.
pub(crate) fn without_tones(marked: &str) -> String {
    marked
        .chars()
        .filter(|c| !SEPARATE_MARKS.contains(c))
        .map(|c| {
            let vowels = "aeiouüAEIOUÜ".chars();
            let mut plain = vowels.filter(|&v| (0..4).any(|t| marked_vowel(v, t) == Some(c)));
            // Most characters aren't ones with a mark.
            if c.is_ascii() {
                c
            } else {
                plain.next().unwrap_or(c)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_the_mark_on_the_right_letter() {
        for (numbered, marked) in [
            ("mao1", "māo"),
            ("shuo1 hua4", "shuō huà"),
            ("dui4 jiu3 gou3", "duì jiǔ gǒu"),
            ("xue2 xi2", "xué xí"),
            ("nu:3 er2", "nǚ ér"),
            ("nu : 3 hai2", "nǚ hái"),
            ("qi3lai2", "qǐ lái"),
            ("nu:3ren2", "nǚ rén"),
            ("lu:e4", "lüè"),
            ("Ou1 zhou1", "Ōu zhōu"),
            ("E2 luo2 si1", "É luó sī"),
            ("dong1 xi5", "dōng xi"),
            ("wan2 r5", "wán r"),
            ("hm5 m2", "hm m\u{301}"),
        ] {
            assert_eq!(with_marks(numbered), marked);
        }
    }

    #[test]
    fn removes_the_tones() {
        for (marked, plain) in [
            ("nǚ ér", "nü er"),
            ("É luó sī", "E luo si"),
            ("hm m\u{301}", "hm m"),
            ("猫 cat", "猫 cat"),
        ] {
            assert_eq!(without_tones(marked), plain);
        }
    }

    #[test]
    fn leaves_everything_else_alone() {
        for text in ["A A", ",", "·", "21", "5", "", "PK", "3C", "B2B"] {
            assert_eq!(with_marks(text), text);
        }
    }
}
