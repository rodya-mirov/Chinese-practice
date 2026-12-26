use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Message, Model, Provider, ProviderError, Sender, Story};

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("Type a message first.")]
    BlankMessage,
    #[error("Get a story first.")]
    NoStory,
    #[error("Another story was requested in the meantime.")]
    StoryChanged,
    #[error("That model isn’t in the list.")]
    UnknownModel,
    #[error(transparent)]
    Provider(#[from] ProviderError),
}

#[derive(Default)]
struct Conversation {
    /// Counts stories, to tell whether a reply still belongs here. 0 means none yet.
    number: u64,
    messages: Vec<Message>,
}

/// The current conversation and the backend that continues it.
pub struct Session {
    provider: Box<dyn Provider>,
    /// Never saved, so that the app always starts with the default.
    model: Mutex<Model>,
    // Never held while waiting on the provider.
    conversation: Mutex<Conversation>,
    /// Counts story requests, so that a slow one can't replace the story of a later one.
    story_requests: AtomicU64,
}

impl Session {
    pub fn new(provider: Box<dyn Provider>) -> Self {
        Self {
            provider,
            model: Mutex::new(Model::DEFAULT),
            conversation: Mutex::default(),
            story_requests: AtomicU64::new(0),
        }
    }

    pub fn model(&self) -> Model {
        *self.model.lock().unwrap()
    }

    /// Takes effect from the next request, and the conversation carries on. A request that is
    /// already waiting is finished by the model it was sent to.
    pub fn choose_model(&self, id: &str) -> Result<(), SessionError> {
        let model = Model::find(id).ok_or(SessionError::UnknownModel)?;
        *self.model.lock().unwrap() = model;
        Ok(())
    }

    /// Starts a new conversation with a story. On failure the old one is kept.
    pub async fn get_story(&self) -> Result<Story, SessionError> {
        let request = self.story_requests.fetch_add(1, Ordering::Relaxed) + 1;
        let story = self.provider.story(self.model()).await?;
        let mut conversation = self.conversation.lock().unwrap();
        if self.story_requests.load(Ordering::Relaxed) != request {
            return Err(SessionError::StoryChanged);
        }
        conversation.number += 1;
        conversation.messages = vec![Message {
            sender: Sender::App,
            // With the title, so that the model can be asked about it.
            text: format!("{}\n\n{}", story.title, story.text),
        }];
        Ok(story)
    }

    /// Returns the reply. Nothing is recorded unless it succeeds, so calling again retries.
    pub async fn send_message(&self, text: String) -> Result<String, SessionError> {
        if text.trim().is_empty() {
            return Err(SessionError::BlankMessage);
        }
        let message = Message {
            sender: Sender::User,
            text,
        };
        let (number, mut history) = {
            let conversation = self.conversation.lock().unwrap();
            (conversation.number, conversation.messages.clone())
        };
        if number == 0 {
            return Err(SessionError::NoStory);
        }
        history.push(message.clone());

        let reply = self.provider.reply(self.model(), &history).await?;

        let mut conversation = self.conversation.lock().unwrap();
        if conversation.number != number {
            return Err(SessionError::StoryChanged);
        }
        conversation.messages.push(message);
        conversation.messages.push(Message {
            sender: Sender::App,
            text: reply.clone(),
        });
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU32};
    use std::time::Duration;

    use async_trait::async_trait;
    use tokio::sync::Notify;

    use super::*;

    #[derive(Default)]
    struct Script {
        stories: AtomicU32,
        failing: AtomicBool,
        hold_replies: AtomicBool,
        reply_started: Notify,
        release_reply: Notify,
        /// The model of each request.
        models: Mutex<Vec<Model>>,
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
            self.check()?;
            let n = self.0.stories.fetch_add(1, Ordering::Relaxed) + 1;
            Ok(Story {
                title: format!("title {n}"),
                text: format!("story {n}"),
            })
        }

        async fn reply(&self, model: Model, history: &[Message]) -> Result<String, ProviderError> {
            self.0.models.lock().unwrap().push(model);
            if self.0.hold_replies.load(Ordering::Relaxed) {
                self.0.reply_started.notify_one();
                self.0.release_reply.notified().await;
            }
            self.check()?;
            Ok(format!("re: {}", history.last().unwrap().text))
        }
    }

    fn session() -> (Session, Arc<Script>) {
        let script = Arc::new(Script::default());
        (Session::new(Box::new(Scripted(script.clone()))), script)
    }

    fn texts(session: &Session) -> Vec<(Sender, String)> {
        let conversation = session.conversation.lock().unwrap();
        conversation
            .messages
            .iter()
            .map(|m| (m.sender, m.text.clone()))
            .collect()
    }

    fn app(text: &str) -> (Sender, String) {
        (Sender::App, text.into())
    }

    fn user(text: &str) -> (Sender, String) {
        (Sender::User, text.into())
    }

    #[tokio::test]
    async fn records_the_story_and_each_exchange() {
        let (session, _) = session();
        session.get_story().await.unwrap();
        assert_eq!(
            session.send_message("你好".into()).await.unwrap(),
            "re: 你好"
        );
        assert_eq!(
            texts(&session),
            [app("title 1\n\nstory 1"), user("你好"), app("re: 你好")]
        );

        session.get_story().await.unwrap();
        assert_eq!(texts(&session), [app("title 2\n\nstory 2")]);
    }

    #[tokio::test]
    async fn retry_after_failure_adds_no_duplicate() {
        let (session, script) = session();
        session.get_story().await.unwrap();

        script.failing.store(true, Ordering::Relaxed);
        assert!(session.send_message("你好".into()).await.is_err());
        assert!(session.get_story().await.is_err());
        assert_eq!(texts(&session), [app("title 1\n\nstory 1")]);

        script.failing.store(false, Ordering::Relaxed);
        session.send_message("你好".into()).await.unwrap();
        assert_eq!(
            texts(&session),
            [app("title 1\n\nstory 1"), user("你好"), app("re: 你好")]
        );
    }

    #[tokio::test]
    async fn drops_a_reply_that_arrives_after_a_new_story() {
        let (session, script) = session();
        session.get_story().await.unwrap();
        script.hold_replies.store(true, Ordering::Relaxed);

        let (reply, ()) = tokio::join!(session.send_message("你好".into()), async {
            script.reply_started.notified().await;
            session.get_story().await.unwrap();
            script.release_reply.notify_one();
        });

        assert!(matches!(reply, Err(SessionError::StoryChanged)));
        assert_eq!(texts(&session), [app("title 2\n\nstory 2")]);
    }

    #[tokio::test]
    async fn rejects_blank_messages() {
        let (session, _) = session();
        session.get_story().await.unwrap();
        let result = session.send_message(" \n\u{3000}".into()).await;
        assert!(matches!(result, Err(SessionError::BlankMessage)));
        assert_eq!(texts(&session), [app("title 1\n\nstory 1")]);
    }

    #[tokio::test]
    async fn rejects_messages_before_a_story() {
        let (session, _) = session();
        let result = session.send_message("你好".into()).await;
        assert!(matches!(result, Err(SessionError::NoStory)));
    }

    #[tokio::test]
    async fn a_new_model_continues_the_same_conversation() {
        let (session, script) = session();
        let [first, second, third] = [Model::DEFAULT, Model::ALL[1], Model::ALL[2]];
        assert_eq!(session.model(), first);
        session.get_story().await.unwrap();
        session.choose_model(second.id).unwrap();
        script.hold_replies.store(true, Ordering::Relaxed);

        // Changing it again during the wait doesn't lose the reply.
        let (reply, ()) = tokio::join!(session.send_message("你好".into()), async {
            script.reply_started.notified().await;
            session.choose_model(third.id).unwrap();
            script.release_reply.notify_one();
        });
        reply.unwrap();
        script.hold_replies.store(false, Ordering::Relaxed);
        session.send_message("再见".into()).await.unwrap();

        assert_eq!(*script.models.lock().unwrap(), [first, second, third]);
        assert_eq!(
            texts(&session),
            [
                app("title 1\n\nstory 1"),
                user("你好"),
                app("re: 你好"),
                user("再见"),
                app("re: 再见"),
            ]
        );
    }

    #[tokio::test]
    async fn a_failed_message_can_be_retried_with_another_model() {
        let (session, script) = session();
        session.get_story().await.unwrap();
        script.failing.store(true, Ordering::Relaxed);
        session.send_message("你好".into()).await.unwrap_err();

        script.failing.store(false, Ordering::Relaxed);
        session.choose_model(Model::ALL[1].id).unwrap();
        session.send_message("你好".into()).await.unwrap();
        assert_eq!(script.models.lock().unwrap().last(), Some(&Model::ALL[1]));
    }

    #[test]
    fn rejects_a_model_that_is_not_listed() {
        let (session, _) = session();
        let result = session.choose_model("someone/else");
        assert!(matches!(result, Err(SessionError::UnknownModel)));
        assert_eq!(session.model(), Model::DEFAULT);
    }

    /// The first story takes longer than the second.
    #[derive(Default)]
    struct SlowFirst(AtomicU32);

    #[async_trait]
    impl Provider for SlowFirst {
        async fn story(&self, _model: Model) -> Result<Story, ProviderError> {
            let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
            tokio::time::sleep(Duration::from_secs(if n == 1 { 2 } else { 1 })).await;
            Ok(Story {
                title: format!("title {n}"),
                text: format!("story {n}"),
            })
        }

        async fn reply(
            &self,
            _model: Model,
            _history: &[Message],
        ) -> Result<String, ProviderError> {
            unreachable!()
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_story_does_not_replace_a_later_one() {
        let session = Session::new(Box::new(SlowFirst::default()));
        let (first, second) = tokio::join!(session.get_story(), session.get_story());
        assert!(matches!(first, Err(SessionError::StoryChanged)));
        assert_eq!(second.unwrap().text, "story 2");
        assert_eq!(
            session.conversation.lock().unwrap().messages[0].text,
            "title 2\n\nstory 2"
        );
    }
}
