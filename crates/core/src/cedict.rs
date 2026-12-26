//! Reads the CC-CEDICT file, whose lines look like `貓 猫 [mao1] /cat/CL:隻|只[zhi1]/`.

/// One line, as it is written in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Line<'a> {
    pub traditional: &'a str,
    pub simplified: &'a str,
    /// With numbers for tones, such as `lu:4 deng1`.
    pub pinyin: &'a str,
    /// With slashes in between.
    pub definitions: &'a str,
}

/// Lines that can't be understood are left out.
pub(crate) fn lines(cedict: &str) -> impl Iterator<Item = Line<'_>> {
    cedict
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let (traditional, rest) = line.split_once(' ')?;
            let (simplified, rest) = rest.split_once(" [")?;
            let (pinyin, rest) = rest.split_once("] /")?;
            Some(Line {
                traditional,
                simplified,
                pinyin,
                definitions: rest.trim_end().strip_suffix('/')?,
            })
        })
}

/// The simplified form of every entry. A word with several readings comes up once for each.
pub(crate) fn words(cedict: &str) -> impl Iterator<Item = &str> {
    lines(cedict).map(|line| line.simplified)
}
