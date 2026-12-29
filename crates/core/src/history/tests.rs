use super::*;

fn chat() -> Chat {
    let story = Story {
        title: "小猫".into(),
        text: "我有一只小猫。".into(),
    };
    let mut chat = Chat::new(story, StoryOptions::default().into(), Model::DEFAULT);
    chat.story.at = "2026-12-26T14:40:17.250Z".parse().unwrap();
    chat
}

#[test]
fn names_say_when_the_chat_started() {
    let folder = tempfile::tempdir().unwrap();
    let mut chat = chat();
    let history = History::new(folder.path().join("not made yet"));
    history.save(&chat).unwrap();
    chat.add_user_message("你好".into());
    history.save(&chat).unwrap();

    let month = folder.path().join("not made yet").join("2026-12");
    let names: Vec<_> = std::fs::read_dir(&month)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    let name = format!("2026-12-26T14-40-17Z_{}.json", chat.id);
    assert_eq!(names, [name.as_str()]);
    let json = std::fs::read_to_string(month.join(name)).unwrap();
    assert_eq!(serde_json::from_str::<Chat>(&json).unwrap(), chat);
}

// The samples are never changed. See `saved/README.md`.
const FIRST: &str = include_str!("../../saved/chat/format-1.json");
const SECOND: &str = include_str!("../../saved/chat/format-2.json");
const THIRD: &str = include_str!("../../saved/chat/format-3.json");
const FOURTH_AT_FIRST: &str = include_str!("../../saved/chat/format-4-first.json");
const FINISHED: &str = include_str!("../../saved/chat/format-4-finished.json");
const INTERRUPTED: &str = include_str!("../../saved/chat/format-4-interrupted.json");

fn read(json: &str) -> Chat {
    serde_json::from_str(json).unwrap()
}

/// Loads it from a file, checks that this left the file alone, and saves it again. Returns the
/// chat, and what is in the file afterwards.
fn load_and_save(json: &str) -> (Chat, Value) {
    let folder = tempfile::tempdir().unwrap();
    let history = History::new(folder.path());
    let path = history.path(&read(json));
    files::save(&path, json).unwrap();
    let chat = history.load(id(1)).unwrap().unwrap();
    assert_eq!(history.all().unwrap(), std::slice::from_ref(&chat));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), json);

    history.save(&chat).unwrap();
    // The same after it was saved again.
    assert_eq!(history.load(id(1)).unwrap().unwrap(), chat);
    let saved = std::fs::read_to_string(&path).unwrap();
    (chat, serde_json::from_str(&saved).unwrap())
}

fn id(number: u128) -> Uuid {
    Uuid::from_u128(0x00000000_0000_4000_8000_000000000000 + number)
}

fn sample_story() -> SavedStory {
    SavedStory {
        id: id(2),
        at: "2026-12-26T14:40:17.250Z".parse().unwrap(),
        model: "maker/model".into(),
        title: "小猫".into(),
        text: "我有一只小猫。".into(),
        unknown: Unknown::new(),
    }
}

fn sample_messages() -> Vec<SavedMessage> {
    vec![
        SavedMessage {
            id: id(3),
            at: "2026-12-26T14:41:00Z".parse().unwrap(),
            sender: Sender::User,
            model: None,
            text: "你好".into(),
            unknown: Unknown::new(),
        },
        SavedMessage {
            id: id(4),
            at: "2026-12-26T14:41:02Z".parse().unwrap(),
            sender: Sender::App,
            model: Some("maker/model".into()),
            text: "Hello!".into(),
            unknown: Unknown::new(),
        },
    ]
}

fn options(dialect: Dialect, review_words: usize) -> ChatOptions {
    let options = StoryOptions {
        dialect,
        review_words,
    };
    options.into()
}

/// It has neither options nor words.
#[test]
fn reads_the_first_format() {
    let expected = Chat {
        format: 1,
        id: id(1),
        options: options(Dialect::Standard, 0),
        words: Vec::new(),
        practice: None,
        practised: None,
        story: sample_story(),
        messages: sample_messages(),
        unknown: Unknown::new(),
    };
    assert_eq!(read(FIRST), expected);
}

/// It has options, but not how many words to practise.
#[test]
fn reads_the_second_format() {
    let expected = Chat {
        format: 2,
        id: id(1),
        options: options(Dialect::Dongbei, 0),
        words: Vec::new(),
        practice: None,
        practised: None,
        story: sample_story(),
        messages: Vec::new(),
        unknown: Unknown::new(),
    };
    assert_eq!(read(SECOND), expected);
}

/// It has words to practise, but not whether they were practised.
#[test]
fn reads_the_third_format() {
    let expected = Chat {
        format: 3,
        id: id(1),
        options: options(Dialect::Standard, 5),
        words: vec!["猫".into()],
        practice: None,
        practised: None,
        story: sample_story(),
        messages: Vec::new(),
        unknown: Unknown::new(),
    };
    assert_eq!(read(THIRD), expected);
}

/// It was only used for a short time, and said when a chat was practised but not with which words.
#[test]
fn reads_the_first_version_of_the_fourth_format() {
    let at = "2026-12-26T15:00:00Z".parse().unwrap();
    let [(_, finished), _] = newest();
    let expected = Chat {
        practice: Some(SavedPractice {
            started: at,
            finished: Some(at),
            ..SavedPractice::default()
        }),
        ..finished.clone()
    };
    let (chat, _) = load_and_save(FOURTH_AT_FIRST);
    assert!(chat.practised());
    assert_eq!(chat, expected);

    // It looked unpractised for a while, so it can have been practised again.
    let mut both: Value = serde_json::from_str(FINISHED).unwrap();
    both["practised"] = "2026-12-26T15:00:00Z".into();
    let (chat, _) = load_and_save(&both.to_string());
    assert_eq!(
        (chat.practice, chat.practised),
        (finished.practice, Some(at))
    );
}

/// Everything that is in `old` is still in `new`, which can have more.
fn assert_kept(old: &Value, new: &Value) {
    match (old, new) {
        (Value::Object(old), Value::Object(new)) => {
            for (name, value) in old {
                assert_kept(value, new.get(name).unwrap_or(&Value::Null));
            }
        }
        (Value::Array(old), Value::Array(new)) => {
            assert_eq!(old.len(), new.len());
            old.iter()
                .zip(new)
                .for_each(|(old, new)| assert_kept(old, new));
        }
        _ => assert_eq!(old, new),
    }
}

#[test]
fn an_older_chat_is_saved_in_the_newest_format() {
    for sample in [FIRST, SECOND, THIRD, FOURTH_AT_FIRST] {
        let (chat, saved) = load_and_save(sample);
        assert_eq!(chat.format, FORMAT);
        assert_eq!(saved["format"], FORMAT);

        let mut old: Value = serde_json::from_str(sample).unwrap();
        let fields = old.as_object_mut().unwrap();
        fields.remove("format");
        // The only field that was replaced.
        if let Some(at) = fields.remove("practised") {
            assert_eq!(saved["practice"]["finished"], at);
        }
        assert_kept(&old, &saved);
    }
}

/// Until 2026-12-29, a chat kept its old number when it was saved with newer fields.
#[test]
fn reads_newer_fields_under_an_older_number() {
    let [(sample, finished), _] = newest();
    for number in 1..FORMAT {
        let mut json: Value = serde_json::from_str(sample).unwrap();
        json["format"] = number.into();
        let (chat, saved) = load_and_save(&json.to_string());
        assert_eq!(chat, finished);
        assert_eq!(saved, serde_json::from_str::<Value>(sample).unwrap());
    }
}

/// The chats in the samples of the newest format.
fn newest() -> [(&'static str, Chat); 2] {
    let practice = SavedPractice {
        started: "2026-12-26T15:00:00Z".parse().unwrap(),
        cards: vec!["猫".into(), "有".into()],
        finished: None,
        unknown: Unknown::new(),
    };
    let interrupted = Chat {
        format: 4,
        id: id(1),
        options: options(Dialect::Standard, 0),
        words: Vec::new(),
        practice: Some(practice.clone()),
        practised: None,
        story: sample_story(),
        messages: Vec::new(),
        unknown: Unknown::new(),
    };
    let finished = Chat {
        options: options(Dialect::Dongbei, 5),
        words: vec!["猫".into(), "狗".into()],
        practice: Some(SavedPractice {
            finished: Some("2026-12-26T15:05:00.500Z".parse().unwrap()),
            ..practice
        }),
        messages: sample_messages(),
        ..interrupted.clone()
    };
    [(FINISHED, finished), (INTERRUPTED, interrupted)]
}

#[test]
fn reads_and_writes_the_newest_format() {
    for (sample, chat) in newest() {
        assert_eq!(chat.format, FORMAT, "a new format needs its own samples");
        assert_eq!(read(sample), chat);
        let folder = tempfile::tempdir().unwrap();
        let history = History::new(folder.path());
        history.save(&chat).unwrap();
        let saved = std::fs::read_to_string(history.path(&chat)).unwrap();
        assert_eq!(saved, sample);
    }
}

/// Such as those of a field that was renamed by mistake.
#[test]
fn keeps_fields_it_does_not_know() {
    let mut json: Value = serde_json::from_str(FINISHED).unwrap();
    json["mood"] = "calm".into();
    for part in ["options", "practice", "story"] {
        json[part]["mood"] = part.into();
    }
    json["messages"][0]["mood"] = serde_json::json!({ "level": [1, 2] });
    let mut chat = read(&json.to_string());
    let names = ["mood"; 5];
    assert_eq!(chat.unknown_fields(), names);

    let folder = tempfile::tempdir().unwrap();
    let history = History::new(folder.path());
    chat.add_user_message("再见".into());
    history.save(&chat).unwrap();
    let saved = std::fs::read_to_string(history.path(&chat)).unwrap();
    let mut saved: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(
        saved["messages"].as_array_mut().unwrap().pop().unwrap()["text"],
        "再见"
    );
    assert_eq!(saved, json);
}

#[test]
fn every_dialect_is_in_a_sample() {
    for dialect in Dialect::ALL {
        let sampled = |(_, chat): &(&str, Chat)| chat.options.story.dialect == *dialect;
        assert!(newest().iter().any(sampled), "{dialect:?}");
    }
}
