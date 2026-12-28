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

/// Changing the format would make the chats people already have unreadable.
#[test]
fn reads_the_first_format() {
    let json = r#"{
        "format": 1,
        "id": "00000000-0000-4000-8000-000000000001",
        "story": {
            "id": "00000000-0000-4000-8000-000000000002",
            "at": "2026-12-26T14:40:17.250Z",
            "model": "maker/model",
            "title": "小猫",
            "text": "我有一只小猫。"
        },
        "messages": [
            {
                "id": "00000000-0000-4000-8000-000000000003",
                "at": "2026-12-26T14:41:00Z",
                "sender": "user",
                "text": "你好"
            },
            {
                "id": "00000000-0000-4000-8000-000000000004",
                "at": "2026-12-26T14:41:02Z",
                "sender": "app",
                "model": "maker/model",
                "text": "Hello!"
            }
        ]
    }"#;
    let chat: Chat = serde_json::from_str(json).unwrap();
    assert_eq!(chat.story.title, "小猫");
    assert_eq!(chat.options.dialect, Dialect::Standard);
    assert_eq!(chat.options.review_words, 0);
    assert!(chat.words.is_empty());
    assert!(chat.practice.is_none());
    assert!(!chat.unanswered());
    assert_eq!(chat.messages[1].model.as_deref(), Some("maker/model"));
}

/// It has options, but not how many words to practise.
#[test]
fn reads_the_second_format() {
    let json = r#"{
        "format": 2,
        "id": "00000000-0000-4000-8000-000000000001",
        "options": { "dialect": "dongbei" },
        "story": {
            "id": "00000000-0000-4000-8000-000000000002",
            "at": "2026-12-26T14:40:17.250Z",
            "model": "maker/model",
            "title": "小猫",
            "text": "我有一只小猫。"
        },
        "messages": []
    }"#;
    let chat: Chat = serde_json::from_str(json).unwrap();
    assert_eq!(chat.options.dialect, Dialect::Dongbei);
    assert!(chat.words.is_empty());
}

/// It has words to practise, but not whether they were practised.
#[test]
fn reads_the_third_format() {
    let json = r#"{
        "format": 3,
        "id": "00000000-0000-4000-8000-000000000001",
        "options": { "dialect": "standard", "review_words": 5 },
        "words": ["猫"],
        "story": {
            "id": "00000000-0000-4000-8000-000000000002",
            "at": "2026-12-26T14:40:17.250Z",
            "model": "maker/model",
            "title": "小猫",
            "text": "我有一只小猫。"
        },
        "messages": []
    }"#;
    let chat: Chat = serde_json::from_str(json).unwrap();
    assert_eq!(chat.words, ["猫"]);
    assert_eq!(chat.practice, None);
}
