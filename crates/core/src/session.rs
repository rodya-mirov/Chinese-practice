use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use uuid::Uuid;

use crate::history::Chat;
use crate::{History, Model, Provider, ProviderError, Story};

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("Type a message first.")]
    BlankMessage,
    #[error("That chat isn’t open.")]
    UnknownChat,
    #[error("The last message has no reply yet.")]
    Unanswered,
    #[error("There is no message waiting for a reply.")]
    NothingToAnswer,
    #[error("The reply is still on its way.")]
    StillWaiting,
    #[error("That model isn’t in the list.")]
    UnknownModel,
    #[error(transparent)]
    Provider(#[from] ProviderError),
}

/// A chat as the interface sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenChat {
    pub id: Uuid,
    #[serde(flatten)]
    pub story: Story,
}

struct LiveChat {
    /// Held while waiting for a reply, so that a message is never answered twice.
    replying: tokio::sync::Mutex<()>,
    // Never held while waiting on the provider. It is held while saving, which is quick, so that
    // an older version can't be saved over a newer one.
    chat: Mutex<Chat>,
}

/// The chats in use, the backend that continues them, and the history that keeps them.
///
/// Every request names its chat, so an answer always reaches the one it belongs to.
pub struct Session {
    provider: Box<dyn Provider>,
    history: History,
    /// Never saved, so that the app always starts with the default.
    model: Mutex<Model>,
    /// They stay here until the app quits, so a chat that couldn't be saved can still go on.
    chats: Mutex<HashMap<Uuid, Arc<LiveChat>>>,
}

impl Session {
    pub fn new(provider: Box<dyn Provider>, history: History) -> Self {
        Self {
            provider,
            history,
            model: Mutex::new(Model::DEFAULT),
            chats: Mutex::default(),
        }
    }

    pub fn model(&self) -> Model {
        *self.model.lock().unwrap()
    }

    /// Takes effect from the next request, and the conversations carry on. A request that is
    /// already waiting is finished by the model it was sent to.
    pub fn choose_model(&self, id: &str) -> Result<(), SessionError> {
        let model = Model::find(id).ok_or(SessionError::UnknownModel)?;
        *self.model.lock().unwrap() = model;
        Ok(())
    }

    /// Starts a new chat with a story. The others aren't affected.
    pub async fn get_story(&self) -> Result<OpenChat, SessionError> {
        let model = self.model();
        let story = self.provider.story(model).await?;
        let chat = Chat::new(story.clone(), model);
        let id = chat.id;
        self.save(&chat);
        let live = Arc::new(LiveChat {
            replying: tokio::sync::Mutex::default(),
            chat: Mutex::new(chat),
        });
        self.chats.lock().unwrap().insert(id, live);
        Ok(OpenChat { id, story })
    }

    /// Returns the reply. The message is kept even if there is none, so to try again, call
    /// [`Self::retry`].
    pub async fn send_message(&self, chat: Uuid, text: String) -> Result<String, SessionError> {
        if text.trim().is_empty() {
            return Err(SessionError::BlankMessage);
        }
        let live = self.live(chat)?;
        {
            let mut chat = live.chat.lock().unwrap();
            if chat.unanswered() {
                return Err(SessionError::Unanswered);
            }
            chat.add_user_message(text);
            self.save(&chat);
        }
        self.reply(&live).await
    }

    /// Returns the reply to the last message. If one is already on its way, waits for that.
    pub async fn retry(&self, chat: Uuid) -> Result<String, SessionError> {
        self.reply(&*self.live(chat)?).await
    }

    /// Removes the last message, if it has no reply.
    pub fn take_back(&self, chat: Uuid) -> Result<(), SessionError> {
        let live = self.live(chat)?;
        let _turn = live
            .replying
            .try_lock()
            .map_err(|_| SessionError::StillWaiting)?;
        let mut chat = live.chat.lock().unwrap();
        if !chat.unanswered() {
            return Err(SessionError::NothingToAnswer);
        }
        chat.messages.pop();
        self.save(&chat);
        Ok(())
    }

    async fn reply(&self, live: &LiveChat) -> Result<String, SessionError> {
        let _turn = live.replying.lock().await;
        let conversation = {
            let chat = live.chat.lock().unwrap();
            if !chat.unanswered() {
                // Answered while this waited for its turn, unless there was never a message.
                let reply = chat.messages.last().map(|reply| reply.text.clone());
                return reply.ok_or(SessionError::NothingToAnswer);
            }
            chat.conversation()
        };
        let model = self.model();
        let reply = self.provider.reply(model, &conversation).await?;
        let mut chat = live.chat.lock().unwrap();
        chat.add_reply(reply.clone(), model);
        self.save(&chat);
        Ok(reply)
    }

    fn live(&self, id: Uuid) -> Result<Arc<LiveChat>, SessionError> {
        let chats = self.chats.lock().unwrap();
        chats.get(&id).cloned().ok_or(SessionError::UnknownChat)
    }

    /// A failure is only logged, because the user should still get what they paid for. The next
    /// save of the same chat includes whatever this one missed.
    fn save(&self, chat: &Chat) {
        if let Err(error) = self.history.save(chat) {
            log::error!("A chat wasn’t saved. {error}");
        }
    }
}

#[cfg(test)]
mod tests;
