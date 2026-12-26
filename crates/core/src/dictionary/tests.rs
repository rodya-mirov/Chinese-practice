use super::*;

// Lines from CC-CEDICT, with some definitions shortened, in the order of the file.
const CEDICT: &str = "\
# CC-CEDICT
#! version=1
作 作 [zuo1] /worker/workshop/
作 作 [zuo4] /to do/to make/
告訴 告诉 [gao4 su4] /to press charges/
告訴 告诉 [gao4 su5] /to tell/to let know/
地方 地方 [di4 fang1] /region/
地方 地方 [di4 fang5] /place/
大學 大学 [Da4 xue2] /the Great Learning/
大學 大学 [da4 xue2] /university/
女孩 女孩 [nu:3 hai2] /girl/
東西 东西 [dong1 xi1] /east and west/
東西 东西 [dong1 xi5] /thing/person/CL:個|个[ge4],件[jian4]/
白 白 [Bai2] /surname Bai/
白 白 [bai2] /white/
睡 睡 [shui4] /to sleep/
看 看 [kan1] /to look after/
看 看 [kan4] /to see/
著 着 [zhao2] /to touch/
著 着 [zhe5] /particle for an action in progress/
説 说 [shuo1] /variant of 說|说[shuo1]/
說 说 [shui4] /to persuade/
說 说 [shuo1] /to speak/to explain/
箇 个 [ge4] /variant of 個|个[ge4]/
個 个 [ge3] /used in 自個兒|自个儿[zi4 ge3 r5]/
個 个 [ge4] /(general classifier)/
長 长 [chang2] /long/length/
長 长 [zhang3] /chief/to grow/
麵 面 [mian4] /flour/noodles/
面 面 [mian4] /face/side/
頁 页 [xie2] /head/
頁 页 [ye4] /page/
this line is broken
";

const UNIHAN: &str = "\
U+4E2A\tkHanyuPinlu\tgè(8000)
U+4F5C\tkHanyuPinlu\tzuò(3000) zuō(12)
U+767D\tkHanyuPinlu\tbái(1500)
U+770B\tkHanyuPinlu\tkàn(6042) kān(66)
U+770B\tkTGHZ2013\t192.150:kān 193.050:kàn
U+7740\tkHanyuPinlu\tzhe(9000) zháo(200)
U+8BF4\tkHanyuPinlu\tshuō(10245)
U+8BF4\tkTGHZ2013\t344.140:shuì 345.070:shuō
U+957F\tkHanyuPinlu\tzhǎng(1879) cháng(1179)
U+957F\tkTGHZ2013\t038.110:cháng 466.110:zhǎng
U+9875\tkTGHZ2013\t437.010,437.020:yè
";

fn dictionary() -> Dictionary {
    Dictionary::new(CEDICT, UNIHAN)
}

/// Each reading with its first definition.
fn found(word: &str) -> Vec<(String, String)> {
    match dictionary().look_up(word) {
        Lookup::Found(entries) => entries
            .iter()
            .map(|e| (e.pinyin.clone(), e.definitions[0].clone()))
            .collect(),
        other => panic!("{word}: {other:?}"),
    }
}

fn readings(word: &str) -> Vec<String> {
    found(word).into_iter().map(|(pinyin, _)| pinyin).collect()
}

#[test]
fn gives_pinyin_with_tone_marks_and_every_definition() {
    assert_eq!(
        dictionary().look_up("女孩"),
        Lookup::Found(&[Entry {
            traditional: "女孩".into(),
            pinyin: "nǚ hái".into(),
            definitions: vec!["girl".into()],
        }])
    );
    let dictionary = dictionary();
    let Lookup::Found(entries) = dictionary.look_up("东西") else {
        panic!();
    };
    // Other words inside a definition are simplified, with tone marks too.
    assert_eq!(
        entries[0].definitions,
        ["thing", "person", "CL:个[gè],件[jiàn]"]
    );
}

#[test]
fn homographs_keep_their_own_definitions() {
    let dictionary = dictionary();
    let Lookup::Found([long, grow]) = dictionary.look_up("长") else {
        panic!();
    };
    assert_eq!(long.pinyin, "cháng");
    assert_eq!(long.definitions, ["long", "length"]);
    assert_eq!(grow.pinyin, "zhǎng");
    assert_eq!(grow.definitions, ["chief", "to grow"]);
    // Read alike, but unrelated.
    assert_eq!(found("面").len(), 2);
}

#[test]
fn commoner_readings_come_first() {
    assert_eq!(readings("看"), ["kàn", "kān"]);
    assert_eq!(readings("作"), ["zuò", "zuō"]);
    assert_eq!(readings("着"), ["zhe", "zháo"]);
}

#[test]
fn corrections_by_hand_come_before_counts() {
    assert_eq!(readings("长"), ["cháng", "zhǎng"]);
    assert_eq!(readings("东西"), ["dōng xi", "dōng xī"]);
    assert_eq!(readings("地方"), ["dì fang", "dì fāng"]);
    assert_eq!(readings("告诉"), ["gào su", "gào sù"]);
}

#[test]
fn names_variants_and_nonstandard_readings_come_last() {
    let meanings = |word| -> Vec<_> { found(word).into_iter().map(|(_, m)| m).collect() };
    assert_eq!(meanings("白"), ["white", "surname Bai"]);
    assert_eq!(meanings("大学"), ["university", "the Great Learning"]);
    assert_eq!(
        meanings("说"),
        ["to speak", "to persuade", "variant of 说[shuō]"]
    );
    assert_eq!(
        meanings("个"),
        [
            "(general classifier)",
            "used in 自个儿[zì gě r]",
            "variant of 个[gè]"
        ]
    );
    assert_eq!(readings("页"), ["yè", "xié"]);
}

#[test]
fn an_unlisted_word_falls_back_to_its_characters() {
    let dictionary = dictionary();
    let Lookup::Characters(characters) = dictionary.look_up("睡鑫看") else {
        panic!();
    };
    let counts: Vec<_> = characters.iter().map(|(c, e)| (*c, e.len())).collect();
    assert_eq!(counts, [('睡', 1), ('鑫', 0), ('看', 2)]);
}

#[test]
fn what_isnt_there_at_all_is_not_found() {
    for text in ["鑫", "鑫鑫", "hello", "，", ""] {
        assert_eq!(dictionary().look_up(text), Lookup::NotFound, "{text}");
    }
}

#[test]
fn only_whole_variant_entries_count_as_variants() {
    let line = |definitions| Line {
        traditional: "稱",
        simplified: "称",
        pinyin: "cheng1",
        definitions,
    };
    assert!(is_variant(&line("old variant of 秤")));
    assert!(is_variant(&line("(literary) variant of 秤")));
    assert!(!is_variant(&line("to weigh (variant of 秤)")));
    assert!(!is_variant(&line("to weigh/variant of 秤")));
}
