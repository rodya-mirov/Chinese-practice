use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use async_trait::async_trait;
use tempfile::TempDir;
use tokio::sync::Notify;

use super::*;
use crate::{Construction, Message, Sender, StoryOptions};

#[derive(Default)]
struct Script {
    stories: AtomicU32,
    failing: AtomicBool,
    /// Quotes a sentence that isn't in the story.
    misquoting: AtomicBool,
    hold_stories: AtomicBool,
    story_started: Notify,
    release_story: Notify,
    hold_replies: AtomicBool,
    reply_started: Notify,
    release_reply: Notify,
    /// The model of each request.
    models: Mutex<Vec<Model>>,
    /// The story options of each request.
    options: Mutex<Vec<StoryOptions>>,
    /// What each reply was asked to continue.
    histories: Mutex<Vec<Vec<Message>>>,
}

struct Scripted(Arc<Script>);

impl Scripted {
    fn check(&self) -> Result<(), ProviderError> {
        if self.0.failing.load(Ordering::Relaxed) {
            return Err(ProviderError("broken".into()));
        }
        Ok(())
    }
}

#[async_trait]
impl Provider for Scripted {
    async fn story(&self, model: Model, request: &StoryRequest) -> Result<Story, ProviderError> {
        self.0.models.lock().unwrap().push(model);
        self.0.options.lock().unwrap().push(request.options.clone());
        if self.0.hold_stories.load(Ordering::Relaxed) {
            self.0.story_started.notify_one();
            self.0.release_story.notified().await;
        }
        self.check()?;
        let n = self.0.stories.fetch_add(1, Ordering::Relaxed) + 1;
        Ok(Story {
            title: format!("title {n}"),
            text: format!("story {n}"),
            construction_sentence: request.construction.as_ref().map(|_| {
                let misquoting = self.0.misquoting.load(Ordering::Relaxed);
                if misquoting {
                    "another".into()
                } else {
                    format!("story {n}")
                }
            }),
        })
    }

    async fn reply(
        &self,
        model: Model,
        options: &StoryOptions,
        history: &[Message],
    ) -> Result<String, ProviderError> {
        self.0.models.lock().unwrap().push(model);
        self.0.options.lock().unwrap().push(options.clone());
        self.0.histories.lock().unwrap().push(history.to_vec());
        if self.0.hold_replies.load(Ordering::Relaxed) {
            self.0.reply_started.notify_one();
            self.0.release_reply.notified().await;
        }
        self.check()?;
        Ok(format!("re: {}", history.last().unwrap().text))
    }
}

struct Setup {
    session: Session,
    script: Arc<Script>,
    folder: TempDir,
}

fn setup() -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    Setup {
        session: open_in(folder.path(), &script),
        script,
        folder,
    }
}

fn open_in(folder: &Path, script: &Arc<Script>) -> Session {
    Session::new(Box::new(Scripted(script.clone())), History::new(folder))
}

impl Setup {
    /// What is on disk, in no particular order.
    fn saved(&self) -> Vec<Chat> {
        let mut chats = Vec::new();
        for month in std::fs::read_dir(self.folder.path()).unwrap() {
            for file in std::fs::read_dir(month.unwrap().path()).unwrap() {
                let json = std::fs::read_to_string(file.unwrap().path()).unwrap();
                chats.push(serde_json::from_str(&json).unwrap());
            }
        }
        chats
    }

    /// The messages on disk after the story.
    fn saved_messages(&self, id: Uuid) -> Vec<(Sender, String)> {
        let chat = self.saved().into_iter().find(|chat| chat.id == id);
        let messages = chat.unwrap().messages.into_iter();
        messages.map(|m| (m.sender, m.text)).collect()
    }
}

fn app(text: &str) -> (Sender, String) {
    (Sender::App, text.into())
}

fn user(text: &str) -> (Sender, String) {
    (Sender::User, text.into())
}

#[tokio::test]
async fn saves_the_story_and_each_exchange() {
    let setup = setup();
    let before = chrono::Utc::now();
    let chat = setup
        .session
        .get_story(StoryOptions::default())
        .await
        .unwrap();
    assert_eq!(chat.story.title, "title 1");
    let second = Model::OTHERS[0];
    setup.session.choose_model(second.id).unwrap();
    let reply = setup.session.send_message(chat.id, "你好".into()).await;
    assert_eq!(reply.unwrap(), "re: 你好");

    let [saved] = &setup.saved()[..] else {
        panic!("expected one chat");
    };
    assert_eq!(saved.id, chat.id);
    assert_eq!(saved.story.text, "story 1");
    assert_eq!(saved.story.model, Model::DEFAULT.id);
    let [message, reply] = &saved.messages[..] else {
        panic!("expected two messages");
    };
    assert_eq!((message.sender, &*message.text), (Sender::User, "你好"));
    assert_eq!(message.model, None);
    assert_eq!((reply.sender, &*reply.text), (Sender::App, "re: 你好"));
    assert_eq!(reply.model.as_deref(), Some(second.id));
    let times = [before, saved.story.at, message.at, reply.at];
    assert!(times.is_sorted(), "{times:?}");
}

#[tokio::test]
async fn the_model_gets_the_story_with_its_title_and_the_whole_conversation() {
    let Setup {
        session, script, ..
    } = &setup();
    let chat = session.get_story(StoryOptions::default()).await.unwrap().id;
    session.send_message(chat, "一".into()).await.unwrap();
    session.send_message(chat, "二".into()).await.unwrap();
    let histories = script.histories.lock().unwrap();
    let last: Vec<_> = histories[1]
        .iter()
        .map(|m| (m.sender, m.text.clone()))
        .collect();
    assert_eq!(
        last,
        [
            app("title 1\n\nstory 1"),
            user("一"),
            app("re: 一"),
            user("二")
        ]
    );
}

#[tokio::test]
async fn a_message_is_saved_before_its_reply_arrives() {
    let setup = setup();
    let Setup {
        session, script, ..
    } = &setup;
    let chat = session.get_story(StoryOptions::default()).await.unwrap().id;
    script.hold_replies.store(true, Ordering::Relaxed);
    let (reply, ()) = tokio::join!(session.send_message(chat, "你好".into()), async {
        script.reply_started.notified().await;
        assert_eq!(setup.saved_messages(chat), [user("你好")]);
        script.release_reply.notify_one();
    });
    reply.unwrap();
    assert_eq!(setup.saved_messages(chat), [user("你好"), app("re: 你好")]);
}

#[tokio::test]
async fn a_model_chosen_during_the_wait_is_not_credited() {
    let setup = setup();
    let Setup {
        session, script, ..
    } = &setup;
    let [first, second] = Model::OTHERS;
    script.hold_stories.store(true, Ordering::Relaxed);
    script.hold_replies.store(true, Ordering::Relaxed);

    session.choose_model(first.id).unwrap();
    let (chat, ()) = tokio::join!(session.get_story(StoryOptions::default()), async {
        script.story_started.notified().await;
        session.choose_model(second.id).unwrap();
        script.release_story.notify_one();
    });
    let (reply, ()) = tokio::join!(
        session.send_message(chat.unwrap().id, "你好".into()),
        async {
            script.reply_started.notified().await;
            session.choose_model(first.id).unwrap();
            script.release_reply.notify_one();
        }
    );
    reply.unwrap();

    let saved = &setup.saved()[0];
    assert_eq!(saved.story.model, first.id);
    assert_eq!(saved.messages[1].model.as_deref(), Some(second.id));
    assert_eq!(*script.models.lock().unwrap(), [first, second]);
}

#[tokio::test]
async fn retrying_adds_no_duplicate_and_uses_the_model_chosen_now() {
    let setup = setup();
    let Setup {
        session, script, ..
    } = &setup;
    let chat = session.get_story(StoryOptions::default()).await.unwrap().id;
    script.failing.store(true, Ordering::Relaxed);
    let failed = session.send_message(chat, "你好".into()).await;
    assert!(matches!(failed, Err(SessionError::Provider(_))));
    assert_eq!(setup.saved_messages(chat), [user("你好")]);
    // Another message would leave the first one without a reply for good.
    let another = session.send_message(chat, "喂".into()).await;
    assert!(matches!(another, Err(SessionError::Unanswered)));

    script.failing.store(false, Ordering::Relaxed);
    session.choose_model(Model::OTHERS[0].id).unwrap();
    assert_eq!(session.retry(chat).await.unwrap(), "re: 你好");
    assert_eq!(setup.saved_messages(chat), [user("你好"), app("re: 你好")]);
    assert_eq!(
        script.models.lock().unwrap().last(),
        Some(&Model::OTHERS[0])
    );
}

#[tokio::test]
async fn retrying_during_the_wait_joins_the_same_request() {
    let setup = setup();
    let Setup {
        session, script, ..
    } = &setup;
    let chat = session.get_story(StoryOptions::default()).await.unwrap().id;
    script.hold_replies.store(true, Ordering::Relaxed);
    let (first, second, ()) = tokio::join!(
        session.send_message(chat, "你好".into()),
        session.retry(chat),
        async {
            script.reply_started.notified().await;
            let early = session.take_back(chat);
            assert!(matches!(early, Err(SessionError::StillWaiting)));
            script.release_reply.notify_one();
        }
    );
    assert_eq!(first.unwrap(), second.unwrap());
    assert_eq!(script.histories.lock().unwrap().len(), 1);
    assert_eq!(setup.saved_messages(chat), [user("你好"), app("re: 你好")]);
}

#[tokio::test]
async fn a_message_can_be_taken_back_only_without_a_reply() {
    let setup = setup();
    let Setup {
        session, script, ..
    } = &setup;
    let chat = session.get_story(StoryOptions::default()).await.unwrap().id;
    let nothing = session.take_back(chat);
    assert!(matches!(nothing, Err(SessionError::NothingToAnswer)));
    let nothing = session.retry(chat).await;
    assert!(matches!(nothing, Err(SessionError::NothingToAnswer)));

    session.send_message(chat, "一".into()).await.unwrap();
    assert!(session.take_back(chat).is_err());
    script.failing.store(true, Ordering::Relaxed);
    session.send_message(chat, "二".into()).await.unwrap_err();
    session.take_back(chat).unwrap();
    assert_eq!(setup.saved_messages(chat), [user("一"), app("re: 一")]);
}

#[tokio::test]
async fn a_late_reply_goes_to_its_own_chat() {
    let setup = setup();
    let Setup {
        session, script, ..
    } = &setup;
    let first = session.get_story(StoryOptions::default()).await.unwrap().id;
    script.hold_replies.store(true, Ordering::Relaxed);
    let (reply, second) = tokio::join!(session.send_message(first, "你好".into()), async {
        script.reply_started.notified().await;
        let second = session.get_story(StoryOptions::default()).await.unwrap().id;
        script.release_reply.notify_one();
        second
    });
    reply.unwrap();
    assert_eq!(setup.saved_messages(first), [user("你好"), app("re: 你好")]);
    assert_eq!(setup.saved_messages(second), []);
}

#[tokio::test]
async fn rejects_blank_messages_and_unknown_chats() {
    let setup = setup();
    let chat = setup
        .session
        .get_story(StoryOptions::default())
        .await
        .unwrap()
        .id;
    let blank = setup.session.send_message(chat, " \n\u{3000}".into()).await;
    assert!(matches!(blank, Err(SessionError::BlankMessage)));
    assert_eq!(setup.saved_messages(chat), []);
    let unknown = setup
        .session
        .send_message(Uuid::new_v4(), "你好".into())
        .await;
    assert!(matches!(unknown, Err(SessionError::UnknownChat)));
}

#[tokio::test]
async fn a_failed_save_loses_nothing() {
    let folder = tempfile::tempdir().unwrap();
    // A file where the folder should be, so nothing can be saved.
    let blocked = folder.path().join("history");
    std::fs::write(&blocked, "").unwrap();
    let session = open_in(&blocked, &Arc::default());
    let chat = session.get_story(StoryOptions::default()).await.unwrap();
    assert_eq!(chat.story.text, "story 1");
    let reply = session.send_message(chat.id, "你好".into()).await.unwrap();
    assert_eq!(reply, "re: 你好");
}

#[test]
fn rejects_a_model_that_is_not_listed() {
    let Setup { session, .. } = setup();
    let result = session.choose_model("someone/else");
    assert!(matches!(result, Err(SessionError::UnknownModel)));
    assert_eq!(session.model(), Model::DEFAULT);
}

/// Puts a chat on disk as if it had started at that time.
fn earlier(folder: &Path, at: &str, title: &str) -> Uuid {
    let story = Story {
        title: title.into(),
        text: "从前……".into(),
        construction_sentence: None,
    };
    let mut chat = Chat::new(story, StoryOptions::default().into(), Model::DEFAULT);
    chat.story.at = at.parse().unwrap();
    History::new(folder).save(&chat).unwrap();
    chat.id
}

/// Each day with its titles.
fn list(session: &Session, zone: &impl TimeZone) -> Vec<(String, Vec<String>)> {
    let days = session.chats(zone).unwrap().into_iter();
    days.map(|day| {
        let titles = day.chats.into_iter().map(|chat| chat.title).collect();
        (day.date.to_string(), titles)
    })
    .collect()
}

fn day(date: &str, titles: &[&str]) -> (String, Vec<String>) {
    (date.into(), titles.iter().map(|&t| t.into()).collect())
}

#[tokio::test]
async fn chats_are_listed_by_the_day_they_started() {
    let Setup {
        session, folder, ..
    } = &setup();
    assert_eq!(list(session, &chrono::Utc), []);
    let folder = folder.path();
    earlier(folder, "2026-11-30T12:00:00Z", "november");
    let old = earlier(folder, "2026-12-24T23:00:00Z", "evening");
    earlier(folder, "2026-12-25T01:00:00Z", "night");
    earlier(folder, "2026-12-25T01:00:00.500Z", "just after");
    let expected = [
        day("2026-12-25", &["just after", "night"]),
        day("2026-12-24", &["evening"]),
        day("2026-11-30", &["november"]),
    ];
    assert_eq!(list(session, &chrono::Utc), expected);

    // Two hours behind, it was still the day before.
    let west = chrono::FixedOffset::west_opt(2 * 3600).unwrap();
    assert_eq!(
        list(session, &west)[0],
        day("2026-12-24", &["just after", "night", "evening"])
    );

    // Continuing one doesn't move it.
    session.open(old).unwrap();
    session.send_message(old, "你好".into()).await.unwrap();
    assert_eq!(list(session, &chrono::Utc), expected);
}

#[tokio::test]
async fn a_chat_goes_on_after_a_restart() {
    let setup = setup();
    let chat = setup
        .session
        .get_story(StoryOptions::default())
        .await
        .unwrap()
        .id;
    let first = setup.session.send_message(chat, "一".into()).await;
    first.unwrap();
    let before = setup.saved();

    let session = open_in(setup.folder.path(), &setup.script);
    let open = session.open(chat).unwrap();
    assert_eq!(open.story.title, "title 1");
    let messages: Vec<_> = open.messages.iter().map(|m| (m.sender, &*m.text)).collect();
    assert_eq!(messages, [(Sender::User, "一"), (Sender::App, "re: 一")]);
    assert!(!open.unanswered);
    assert_eq!(setup.saved(), before);

    session.send_message(chat, "二".into()).await.unwrap();
    let histories = setup.script.histories.lock().unwrap();
    let texts: Vec<_> = histories[1].iter().map(|m| &*m.text).collect();
    assert_eq!(texts, ["title 1\n\nstory 1", "一", "re: 一", "二"]);
    // What was there keeps its times and ids.
    let after = setup.saved();
    assert_eq!(after[0].messages[..2], before[0].messages);
    assert_eq!(after[0].story, before[0].story);
}

#[tokio::test]
async fn a_message_without_a_reply_can_be_retried_after_a_restart() {
    let setup = setup();
    let chat = setup
        .session
        .get_story(StoryOptions::default())
        .await
        .unwrap()
        .id;
    setup.script.failing.store(true, Ordering::Relaxed);
    let failed = setup.session.send_message(chat, "你好".into()).await;
    failed.unwrap_err();
    setup.script.failing.store(false, Ordering::Relaxed);

    let session = open_in(setup.folder.path(), &setup.script);
    assert!(session.open(chat).unwrap().unanswered);
    assert_eq!(session.retry(chat).await.unwrap(), "re: 你好");
    assert!(!session.open(chat).unwrap().unanswered);
    assert_eq!(setup.saved_messages(chat), [user("你好"), app("re: 你好")]);
}

#[tokio::test]
async fn an_unreadable_file_only_affects_its_own_chat() {
    let Setup {
        session, folder, ..
    } = &setup();
    let folder = folder.path();
    let good = earlier(folder, "2026-12-24T10:00:00Z", "good");
    let bad = earlier(folder, "2026-12-24T11:00:00Z", "bad");
    let newer = earlier(folder, "2026-12-24T12:00:00Z", "newer");
    let month = folder.join("2026-12");
    let file = |time: &str, id: Uuid| month.join(format!("2026-12-24T{time}-00-00Z_{id}.json"));
    std::fs::write(file("11", bad), "{").unwrap();
    let json = std::fs::read_to_string(file("12", newer)).unwrap();
    let json = json.replace("\"format\": 10,", "\"format\": 11,");
    std::fs::write(file("12", newer), json).unwrap();
    std::fs::copy(file("10", good), month.join("a copy.json")).unwrap();
    std::fs::write(month.join(".DS_Store"), "").unwrap();
    std::fs::write(folder.join(".DS_Store"), "").unwrap();

    assert_eq!(list(session, &chrono::Utc), [day("2026-12-24", &["good"])]);
    session.open(good).unwrap();
    for id in [bad, newer] {
        assert!(matches!(session.open(id), Err(SessionError::History(_))));
    }
    let unknown = session.open(Uuid::new_v4());
    assert!(matches!(unknown, Err(SessionError::UnknownChat)));
}

#[tokio::test]
async fn an_older_chat_changes_its_format_only_when_it_is_continued() {
    let setup = setup();
    let sample = include_str!("../../saved/chat/format-1.json");
    let chat: Chat = serde_json::from_str(sample).unwrap();
    let month = setup.folder.path().join("2026-12");
    let file = month.join(format!("2026-12-26T14-40-17Z_{}.json", chat.id));
    std::fs::create_dir(&month).unwrap();
    std::fs::write(&file, sample).unwrap();
    let saved = || std::fs::read_to_string(&file).unwrap();

    assert_eq!(setup.session.chats(&chrono::Utc).unwrap().len(), 1);
    setup.session.open(chat.id).unwrap();
    assert_eq!(saved(), sample);

    let reply = setup.session.send_message(chat.id, "再见".into()).await;
    reply.unwrap();
    assert!(!saved().contains("\"format\": 1,"), "{}", saved());
    let messages = [user("你好"), app("Hello!"), user("再见"), app("re: 再见")];
    assert_eq!(setup.saved_messages(chat.id), messages);
}

#[tokio::test]
async fn a_copied_month_changes_nothing() {
    let Setup {
        session, folder, ..
    } = &setup();
    let folder = folder.path();
    let id = earlier(folder, "2026-12-24T10:00:00Z", "good");
    let name = format!("2026-12-24T10-00-00Z_{id}.json");
    // Several, because folders are read in no particular order.
    for copy in ["0", "2026-12 2", "2026-12 copy", "backup", "zz"] {
        std::fs::create_dir(folder.join(copy)).unwrap();
        let copy = folder.join(copy).join(&name);
        std::fs::copy(folder.join("2026-12").join(&name), copy).unwrap();
    }
    assert_eq!(list(session, &chrono::Utc), [day("2026-12-24", &["good"])]);
    assert_eq!(session.open(id).unwrap().story.title, "good");
}

#[cfg(unix)]
#[tokio::test]
async fn an_unreadable_month_only_affects_its_own_chats() {
    use std::os::unix::fs::PermissionsExt as _;
    let Setup {
        session, folder, ..
    } = &setup();
    let folder = folder.path();
    earlier(folder, "2026-11-30T12:00:00Z", "november");
    let good = earlier(folder, "2026-12-24T10:00:00Z", "good");
    let allow = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(folder.join("2026-11"), mode).unwrap();
    };
    allow(0o000);
    let listed = list(session, &chrono::Utc);
    let opened = session.open(good);
    allow(0o700);
    assert_eq!(listed, [day("2026-12-24", &["good"])]);
    opened.unwrap();
}

#[tokio::test]
async fn a_chat_that_was_not_saved_is_still_listed() {
    let folder = tempfile::tempdir().unwrap();
    let session = open_in(folder.path(), &Arc::default());
    // A file where the month's folder should be, so nothing can be saved.
    let month = chrono::Utc::now().format("%Y-%m").to_string();
    std::fs::write(folder.path().join(month), "").unwrap();
    let chat = session.get_story(StoryOptions::default()).await.unwrap();
    assert_eq!(session.chats(&chrono::Utc).unwrap()[0].chats[0].id, chat.id);
    assert_eq!(session.open(chat.id).unwrap(), chat);
}

#[tokio::test]
async fn a_chat_keeps_the_options_of_its_story() {
    let setup = setup();
    let dongbei = StoryOptions {
        dialect: Dialect::Dongbei,
        ..StoryOptions::default()
    };
    let chat = setup.session.get_story(dongbei.clone()).await.unwrap();
    assert_eq!(chat.dialect, Some("东北话"));
    // Another story in between, and a restart, change nothing about it.
    let standard = StoryOptions::default();
    let other = setup.session.get_story(standard.clone()).await.unwrap();
    assert_eq!(other.dialect, None);

    let session = open_in(setup.folder.path(), &setup.script);
    assert_eq!(session.open(chat.id).unwrap().dialect, Some("东北话"));
    let reply = session.send_message(chat.id, "啥意思？".into()).await;
    reply.unwrap();
    assert_eq!(
        *setup.script.options.lock().unwrap(),
        [dongbei.clone(), standard, dongbei]
    );
}

#[tokio::test]
async fn messages_are_found_by_their_place() {
    let setup = setup();
    let session = &setup.session;
    let chat = session.get_story(StoryOptions::default()).await.unwrap().id;
    session.send_message(chat, "你好".into()).await.unwrap();

    let saved = &setup.saved()[0];
    assert_eq!(session.message_id(chat, None), Some(saved.story.id));
    for (place, message) in saved.messages.iter().enumerate() {
        assert_eq!(session.message_id(chat, Some(place)), Some(message.id));
    }
    assert_eq!(session.message_id(chat, Some(2)), None);
    assert_eq!(session.message_id(Uuid::new_v4(), None), None);
}

#[tokio::test]
async fn a_chat_keeps_the_words_its_story_was_asked_for() {
    let setup = setup();
    let request = StoryRequest::new(
        StoryOptions::default(),
        vec!["猫".into(), "狗".into()],
        crate::prompts::Premise::original(),
    );
    let chat = setup.session.get_story(request).await.unwrap().id;
    assert_eq!(setup.saved()[0].words, ["猫", "狗"]);

    // Also after it goes on in another session.
    let session = open_in(setup.folder.path(), &setup.script);
    session.open(chat).unwrap();
    assert_eq!(session.words(chat).unwrap(), ["猫", "狗"]);
    session.send_message(chat, "你好".into()).await.unwrap();
    assert_eq!(setup.saved()[0].words, ["猫", "狗"]);
}

#[tokio::test]
async fn a_chat_keeps_what_its_story_was_made_from() {
    let setup = setup();
    let premise = crate::prompts::Premise::original();
    let request = StoryRequest {
        construction: Construction::find("jiushi-ye").cloned(),
        ..StoryRequest::new(StoryOptions::default(), vec!["猫".into()], premise.clone())
    };
    let chat = setup.session.get_story(request.clone()).await.unwrap().id;

    // Also after a restart, and after the chat goes on.
    let session = open_in(setup.folder.path(), &setup.script);
    session.open(chat).unwrap();
    session.send_message(chat, "你好".into()).await.unwrap();
    for session in [&setup.session, &session] {
        let origin = session.origin(chat).unwrap();
        assert_eq!(origin.model, Model::DEFAULT.name);
        assert_eq!(origin.words, ["猫"]);
        assert_eq!(
            session.construction(chat).unwrap().as_deref(),
            Some("jiushi-ye")
        );
        let construction = origin.construction.unwrap();
        assert_eq!(construction.pattern, "就是…也…");
        assert_eq!(construction.sentence.as_deref(), Some("story 1"));
        assert_eq!(origin.premise.as_ref(), Some(&premise));
        assert_eq!(origin.custom_premise, None);
        let prompt = origin.prompt.unwrap();
        let sent = crate::prompts::for_story(&request);
        assert_eq!(
            [&prompt.system, &prompt.request],
            [&sent[0].content, &sent[1].content]
        );
        assert!(prompt.request.contains(&premise.person));
        assert!(prompt.construction_description.is_some());
    }
}

#[tokio::test]
async fn a_chat_keeps_what_the_user_wrote_for_its_story() {
    let setup = setup();
    let about = crate::prompts::About::Custom("Two sisters open a bakery.".into());
    let request = StoryRequest::new(StoryOptions::default(), Vec::new(), about);
    let chat = setup.session.get_story(request).await.unwrap().id;

    // Also after a restart.
    let session = open_in(setup.folder.path(), &setup.script);
    session.open(chat).unwrap();
    let origin = session.origin(chat).unwrap();
    let custom = origin.custom_premise.unwrap();
    assert_eq!(custom, "Two sisters open a bakery.");
    assert_eq!(origin.premise, None);
    assert!(origin.prompt.unwrap().request.ends_with(&custom));
}

#[tokio::test]
async fn a_chat_remembers_how_far_its_practice_has_come() {
    let setup = setup();
    let chat = setup.session.get_story(StoryOptions::default()).await;
    let chat = chat.unwrap();
    assert_eq!(chat.practice, ChatPractice::New);
    let listed = |session: &Session| session.chats(&Utc).unwrap()[0].chats[0].practised;
    assert!(!listed(&setup.session));

    let started = Utc::now();
    let words = vec!["猫".to_string(), "狗".to_string()];
    setup
        .session
        .start_practice(
            chat.id,
            SavedPractice {
                started,
                cards: words.clone(),
                construction: Some("jiushi-ye".into()),
                ..SavedPractice::default()
            },
        )
        .unwrap();
    assert!(!listed(&setup.session));

    // After a restart, and when the chat goes on. Starting again changes nothing.
    let session = open_in(setup.folder.path(), &setup.script);
    let open = session.open(chat.id).unwrap();
    assert_eq!(open.practice, ChatPractice::Started);
    session.send_message(chat.id, "你好".into()).await.unwrap();
    session
        .start_practice(
            chat.id,
            SavedPractice {
                cards: vec!["鸟".into()],
                ..SavedPractice::default()
            },
        )
        .unwrap();
    let practice = session.practice(chat.id).unwrap().unwrap();
    assert_eq!((practice.started, practice.cards), (started, words));
    assert_eq!(practice.construction.as_deref(), Some("jiushi-ye"));

    session.finish_practice(chat.id).unwrap();
    assert!(listed(&session));
    let session = open_in(setup.folder.path(), &setup.script);
    assert!(listed(&session));
    let open = session.open(chat.id).unwrap();
    assert_eq!(open.practice, ChatPractice::Finished);

    let unknown = session.finish_practice(Uuid::new_v4());
    assert!(matches!(unknown, Err(SessionError::UnknownChat)));
}

#[tokio::test]
async fn a_construction_only_counts_if_it_was_found_in_the_story() {
    let setup = setup();
    for (misquoting, expected) in [(false, Some("jiushi-ye")), (true, None)] {
        setup.script.misquoting.store(misquoting, Ordering::Relaxed);
        let request = StoryRequest {
            construction: Construction::find("jiushi-ye").cloned(),
            ..StoryOptions::default().into()
        };
        let chat = setup.session.get_story(request).await.unwrap().id;
        let found = setup.session.construction(chat).unwrap();
        assert_eq!(found.as_deref(), expected);
    }
}

#[tokio::test]
async fn practice_with_only_a_construction_starts() {
    let setup = setup();
    let chat = setup.session.get_story(StoryOptions::default()).await;
    let chat = chat.unwrap().id;
    let practice = SavedPractice {
        construction: Some("jiushi-ye".into()),
        ..SavedPractice::default()
    };
    setup.session.start_practice(chat, practice).unwrap();
    let open = setup.session.open(chat).unwrap();
    assert_eq!(open.practice, ChatPractice::Started);
}

#[tokio::test]
async fn practice_without_cards_can_be_finished_but_doesnt_start() {
    let setup = setup();
    let chat = setup.session.get_story(StoryOptions::default()).await;
    let chat = chat.unwrap().id;
    let session = &setup.session;
    session
        .start_practice(chat, SavedPractice::default())
        .unwrap();
    // Later messages may still have words to practise.
    assert_eq!(session.practice(chat).unwrap(), None);

    session.finish_practice(chat).unwrap();
    let open = session.open(chat).unwrap();
    assert_eq!(open.practice, ChatPractice::Finished);
}

#[tokio::test]
async fn the_ids_of_a_chat_are_those_that_lookups_are_logged_with() {
    let setup = setup();
    let chat = setup.session.get_story(StoryOptions::default()).await;
    let chat = chat.unwrap().id;
    let sent = setup.session.send_message(chat, "你好".into()).await;
    sent.unwrap();
    let ids = [None, Some(0), Some(1)].map(|place| setup.session.message_id(chat, place).unwrap());
    assert_eq!(setup.session.message_ids(chat).unwrap(), ids);
    let unknown = setup.session.message_ids(Uuid::new_v4());
    assert!(matches!(unknown, Err(SessionError::UnknownChat)));
}

#[tokio::test]
async fn the_texts_of_a_chat_include_its_title_and_every_message() {
    let setup = setup();
    let chat = setup.session.get_story(StoryOptions::default()).await;
    let chat = chat.unwrap().id;
    setup
        .session
        .send_message(chat, "你好".into())
        .await
        .unwrap();
    let texts = setup.session.texts(chat).unwrap();
    assert_eq!(texts, ["title 1", "story 1", "你好", "re: 你好"]);
    let unknown = setup.session.texts(Uuid::new_v4());
    assert!(matches!(unknown, Err(SessionError::UnknownChat)));
}
