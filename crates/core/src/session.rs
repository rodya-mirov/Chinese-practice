use std::cmp::Reverse;
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::history::Chat;
use crate::prompts::Premise;
use crate::{
    Dialect, History, Message, Model, Provider, ProviderError, SavedPractice, Story, StoryRequest,
};

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("Type a message first.")]
    BlankMessage,
    #[error("That chat can’t be found.")]
    UnknownChat,
    #[error("Couldn’t read the saved chats: {0}")]
    History(#[from] io::Error),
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
    /// The name of its dialect. None for standard Mandarin.
    pub dialect: Option<&'static str>,
    /// Everything after the story.
    pub messages: Vec<Message>,
    /// Whether the last message has no reply. One may still be on its way, and then the message
    /// can't be taken back yet.
    pub unanswered: bool,
    pub practice: ChatPractice,
}

/// How far the practising of a chat's words has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatPractice {
    New,
    Started,
    Finished,
}

/// What a story was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Origin {
    pub at: DateTime<Utc>,
    /// The name of the model that wrote it, or its id if it isn't in the list any more.
    pub model: String,
    pub dialect: &'static str,
    pub vocabulary: &'static str,
    pub grammar: &'static str,
    /// The words to practise that it was asked to use.
    pub words: Vec<String>,
    /// The construction to practise that it was asked to use.
    pub construction: Option<AskedConstruction>,
    /// What it was asked to be about, if that was drawn.
    pub premise: Option<Premise>,
    /// What it was asked to be about, if the user wrote that.
    pub custom_premise: Option<String>,
    /// None if it is from before this was kept, as for what it was asked to be about.
    pub prompt: Option<Prompt>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskedConstruction {
    pub pattern: String,
    /// The sentence of the story that uses it, if one was found.
    pub sentence: Option<String>,
}

/// Everything the model was told, word for word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Prompt {
    pub system: String,
    pub request: String,
    /// What the answer's title and text should hold.
    pub title_description: String,
    pub text_description: String,
    /// The same for the sentence with the construction, if there was one to practise.
    pub construction_description: Option<String>,
}

impl From<&Chat> for Origin {
    fn from(chat: &Chat) -> Self {
        let options = &chat.options.story;
        let model = &chat.story.model;
        let premise = chat.premise.as_ref().map(|premise| Premise {
            person: premise.person.clone(),
            place: premise.place.clone(),
            situation: premise.situation.clone(),
            pack: premise.pack.clone(),
        });
        let prompt = chat.prompt.as_ref().map(|prompt| {
            let told = |role: &str| {
                let messages = prompt
                    .messages
                    .iter()
                    .filter(|message| message.role == role);
                let texts: Vec<_> = messages.map(|message| message.content.as_str()).collect();
                texts.join("\n\n")
            };
            Prompt {
                system: told("system"),
                request: told("user"),
                title_description: prompt.title_description.clone(),
                text_description: prompt.text_description.clone(),
                construction_description: prompt.construction_description.clone(),
            }
        });
        Self {
            at: chat.story.at,
            model: Model::find(model).map_or_else(|| model.clone(), |model| model.name.into()),
            dialect: options.dialect.name(),
            vocabulary: options.vocabulary.name(),
            grammar: options.grammar.name(),
            words: chat.words.clone(),
            construction: chat.construction.as_ref().map(|asked| AskedConstruction {
                pattern: asked.pattern.clone(),
                sentence: asked.sentence.clone(),
            }),
            premise,
            custom_premise: chat.custom_premise.clone(),
            prompt,
        }
    }
}

impl From<&Chat> for OpenChat {
    fn from(chat: &Chat) -> Self {
        Self {
            id: chat.id,
            story: Story {
                title: chat.story.title.clone(),
                text: chat.story.text.clone(),
                construction_sentence: None,
            },
            dialect: match chat.options.story.dialect {
                Dialect::Standard => None,
                dialect => Some(dialect.name()),
            },
            messages: chat.messages().collect(),
            unanswered: chat.unanswered(),
            practice: match &chat.practice {
                None => ChatPractice::New,
                Some(_) if chat.practised() => ChatPractice::Finished,
                Some(_) => ChatPractice::Started,
            },
        }
    }
}

/// The chats that started on one day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Day {
    pub date: NaiveDate,
    /// The one started last comes first.
    pub chats: Vec<ListedChat>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListedChat {
    pub id: Uuid,
    pub title: String,
    /// Whether the practising of its words is finished.
    pub practised: bool,
}

/// A chat that has been started or opened since the app started.
struct LiveChat {
    /// Held while waiting for a reply, so that a message is never answered twice.
    replying: tokio::sync::Mutex<()>,
    // Never held while waiting on the provider. It is held while saving, which is quick, so that
    // an older version can't be saved over a newer one.
    chat: Mutex<Chat>,
}

impl LiveChat {
    fn new(chat: Chat) -> Arc<Self> {
        Arc::new(Self {
            replying: tokio::sync::Mutex::default(),
            chat: Mutex::new(chat),
        })
    }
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
    pub async fn get_story(
        &self,
        request: impl Into<StoryRequest>,
    ) -> Result<OpenChat, SessionError> {
        let request = request.into();
        let model = self.model();
        let story = self.provider.story(model, &request).await?;
        let chat = Chat::new(story, request, model);
        self.save(&chat);
        let open = OpenChat::from(&chat);
        let mut chats = self.chats.lock().unwrap();
        chats.insert(chat.id, LiveChat::new(chat));
        Ok(open)
    }

    /// Every chat, by the day it started in this time zone. The newest comes first.
    pub fn chats<Tz: TimeZone>(&self, zone: &Tz) -> Result<Vec<Day>, SessionError> {
        let listed = |chat: &Chat| {
            let listed = ListedChat {
                id: chat.id,
                title: chat.story.title.clone(),
                practised: chat.practised(),
            };
            (chat.story.at, listed)
        };
        let saved = self.history.all()?;
        let mut all: HashMap<_, _> = saved.iter().map(|chat| (chat.id, listed(chat))).collect();
        // Those that couldn't be saved are still here.
        for (&id, live) in &*self.chats.lock().unwrap() {
            all.insert(id, listed(&live.chat.lock().unwrap()));
        }
        let mut all: Vec<_> = all.into_values().collect();
        all.sort_by_key(|(started, chat)| Reverse((*started, chat.id)));

        let mut days: Vec<Day> = Vec::new();
        for (started, chat) in all {
            let date = started.with_timezone(zone).date_naive();
            match days.last_mut() {
                Some(day) if day.date == date => day.chats.push(chat),
                _ => days.push(Day {
                    date,
                    chats: vec![chat],
                }),
            }
        }
        Ok(days)
    }

    /// Gets a chat ready to be continued. This changes nothing about it.
    pub fn open(&self, id: Uuid) -> Result<OpenChat, SessionError> {
        let live = match self.live(id) {
            Ok(live) => live,
            Err(_) => {
                let chat = self.history.load(id)?.ok_or(SessionError::UnknownChat)?;
                let mut chats = self.chats.lock().unwrap();
                // Keeps the one that is there, if it was opened twice at once.
                chats
                    .entry(id)
                    .or_insert_with(|| LiveChat::new(chat))
                    .clone()
            }
        };
        let chat = live.chat.lock().unwrap();
        Ok(OpenChat::from(&*chat))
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
        let (options, conversation) = {
            let chat = live.chat.lock().unwrap();
            if !chat.unanswered() {
                // Answered while this waited for its turn, unless there was never a message.
                let reply = chat.messages.last().map(|reply| reply.text.clone());
                return reply.ok_or(SessionError::NothingToAnswer);
            }
            (chat.options.story.clone(), chat.conversation())
        };
        let model = self.model();
        let reply = self.provider.reply(model, &options, &conversation).await?;
        let mut chat = live.chat.lock().unwrap();
        chat.add_reply(reply.clone(), model);
        self.save(&chat);
        Ok(reply)
    }

    /// Everything in a chat: the title, the story and every message.
    pub fn texts(&self, chat: Uuid) -> Result<Vec<String>, SessionError> {
        let live = self.live(chat)?;
        let chat = live.chat.lock().unwrap();
        let messages = chat.messages.iter().map(|message| message.text.clone());
        let story = [chat.story.title.clone(), chat.story.text.clone()];
        Ok(story.into_iter().chain(messages).collect())
    }

    /// The ids of the story of a chat and of every message.
    pub fn message_ids(&self, chat: Uuid) -> Result<Vec<Uuid>, SessionError> {
        let live = self.live(chat)?;
        let chat = live.chat.lock().unwrap();
        let messages = chat.messages.iter().map(|message| message.id);
        Ok(std::iter::once(chat.story.id).chain(messages).collect())
    }

    /// The words to practise that the story of a chat was asked for.
    pub fn words(&self, chat: Uuid) -> Result<Vec<String>, SessionError> {
        let live = self.live(chat)?;
        let chat = live.chat.lock().unwrap();
        Ok(chat.words.clone())
    }

    /// The id of the construction to practise that the story of a chat was asked for, if it was found
    /// in the story.
    pub fn construction(&self, chat: Uuid) -> Result<Option<String>, SessionError> {
        let live = self.live(chat)?;
        let chat = live.chat.lock().unwrap();
        let found = chat.construction.as_ref();
        let found = found.filter(|construction| construction.sentence.is_some());
        Ok(found.map(|construction| construction.id.clone()))
    }

    /// What the story of a chat was made from.
    pub fn origin(&self, chat: Uuid) -> Result<Origin, SessionError> {
        let live = self.live(chat)?;
        let chat = live.chat.lock().unwrap();
        Ok(Origin::from(&*chat))
    }

    /// The practising of a chat, if it was started before.
    pub fn practice(&self, chat: Uuid) -> Result<Option<SavedPractice>, SessionError> {
        let live = self.live(chat)?;
        let chat = live.chat.lock().unwrap();
        Ok(chat.practice.clone())
    }

    /// Remembers what got a card, so that the practising can go on after an interruption. Without
    /// any card it hasn't started, because the rest of the conversation may still bring some.
    pub fn start_practice(&self, chat: Uuid, practice: SavedPractice) -> Result<(), SessionError> {
        let live = self.live(chat)?;
        if practice.card_ids().next().is_none() {
            return Ok(());
        }
        let mut chat = live.chat.lock().unwrap();
        chat.start_practice(practice);
        self.save(&chat);
        Ok(())
    }

    /// Closes a chat for practice. It can still be continued.
    pub fn finish_practice(&self, chat: Uuid) -> Result<(), SessionError> {
        let live = self.live(chat)?;
        let mut chat = live.chat.lock().unwrap();
        // It can be finished without any cards, and then it never started.
        chat.start_practice(SavedPractice {
            started: Utc::now(),
            ..SavedPractice::default()
        });
        if let Some(practice) = &mut chat.practice {
            practice.finished.get_or_insert_with(Utc::now);
            self.save(&chat);
        }
        Ok(())
    }

    /// The id of a message in a chat, by its place after the story, or of the story itself.
    pub fn message_id(&self, chat: Uuid, place: Option<usize>) -> Option<Uuid> {
        let live = self.live(chat).ok()?;
        let chat = live.chat.lock().unwrap();
        match place {
            None => Some(chat.story.id),
            Some(place) => chat.messages.get(place).map(|message| message.id),
        }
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
