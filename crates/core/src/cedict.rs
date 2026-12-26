//! Reads the CC-CEDICT file, whose lines look like `貓 猫 [mao1] /cat/CL:隻|只[zhi1]/`.

/// The simplified form of every entry. A word with several readings comes up once for each.
pub(crate) fn words(cedict: &str) -> impl Iterator<Item = &str> {
    cedict
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split(' ').nth(1))
}
