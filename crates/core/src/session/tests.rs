use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use async_trait::async_trait;
use tempfile::TempDir;
use tokio::sync::Notify;

use super::*;
use crate::{Message, Sender};

#[derive(Default)]
struct Script {
    stories: AtomicU32,
    failing: AtomicBool,
    hold_stories: AtomicBool,
    story_started: Notify,
    release_story: Notify,
    hold_replies: AtomicBool,
    reply_started: Notify,
    release_reply: Notify,
    /// The model of each request.
    models: Mutex<Vec<Model>>,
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
    async fn story(&self, model: Model) -> Result<Story, ProviderError> {
        self.0.models.lock().unwrap().push(model);
        if self.0.hold_stories.load(Ordering::Relaxed) {
            self.0.story_started.notify_one();
            self.0.release_story.notified().await;
        }
        self.check()?;
        let n = self.0.stories.fetch_add(1, Ordering::Relaxed) + 1;
        Ok(Story {
            title: format!("title {n}"),
            text: format!("story {n}"),
        })
    }

    async fn reply(&self, model: Model, history: &[Message]) -> Result<String, ProviderError> {
        self.0.models.lock().unwrap().push(model);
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
    let chat = setup.session.get_story().await.unwrap();
    assert_eq!(chat.story.title, "title 1");
    let second = Model::ALL[1];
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
    let chat = session.get_story().await.unwrap().id;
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
    let chat = session.get_story().await.unwrap().id;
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
    let [first, second] = [Model::ALL[0], Model::ALL[1]];
    script.hold_stories.store(true, Ordering::Relaxed);
    script.hold_replies.store(true, Ordering::Relaxed);

    session.choose_model(first.id).unwrap();
    let (chat, ()) = tokio::join!(session.get_story(), async {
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
    let chat = session.get_story().await.unwrap().id;
    script.failing.store(true, Ordering::Relaxed);
    let failed = session.send_message(chat, "你好".into()).await;
    assert!(matches!(failed, Err(SessionError::Provider(_))));
    assert_eq!(setup.saved_messages(chat), [user("你好")]);
    // Another message would leave the first one without a reply for good.
    let another = session.send_message(chat, "喂".into()).await;
    assert!(matches!(another, Err(SessionError::Unanswered)));

    script.failing.store(false, Ordering::Relaxed);
    session.choose_model(Model::ALL[1].id).unwrap();
    assert_eq!(session.retry(chat).await.unwrap(), "re: 你好");
    assert_eq!(setup.saved_messages(chat), [user("你好"), app("re: 你好")]);
    assert_eq!(script.models.lock().unwrap().last(), Some(&Model::ALL[1]));
}

#[tokio::test]
async fn retrying_during_the_wait_joins_the_same_request() {
    let setup = setup();
    let Setup {
        session, script, ..
    } = &setup;
    let chat = session.get_story().await.unwrap().id;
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
    let chat = session.get_story().await.unwrap().id;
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
    let first = session.get_story().await.unwrap().id;
    script.hold_replies.store(true, Ordering::Relaxed);
    let (reply, second) = tokio::join!(session.send_message(first, "你好".into()), async {
        script.reply_started.notified().await;
        let second = session.get_story().await.unwrap().id;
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
    let chat = setup.session.get_story().await.unwrap().id;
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
    let chat = session.get_story().await.unwrap();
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
