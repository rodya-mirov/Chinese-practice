use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::prompts::Premise;
use crate::{Ideas, Model, StoryOptions};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Story {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sender {
    User,
    App,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    pub sender: Sender,
    pub text: String,
}

/// What a new story should be like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryRequest {
    pub options: StoryOptions,
    /// Words to practise, which the story should use.
    pub words: Vec<String>,
    pub premise: Premise,
}

impl StoryRequest {
    /// With a premise drawn from the ideas.
    pub fn new(options: StoryOptions, words: Vec<String>, ideas: &Ideas) -> Self {
        Self {
            options,
            words,
            premise: ideas.draw(),
        }
    }
}

/// Without any words to practise, and about one of the original ideas.
impl From<StoryOptions> for StoryRequest {
    fn from(options: StoryOptions) -> Self {
        Self::new(options, Vec::new(), &Ideas::original())
    }
}

/// The message is shown to the user as it is.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ProviderError(pub String);

/// Whatever writes the stories and replies.
#[async_trait]
pub trait Provider: Send + Sync {
    async fn story(&self, model: Model, request: &StoryRequest) -> Result<Story, ProviderError>;

    /// `history` ends with the user's newest message. `options` are those of the story.
    async fn reply(
        &self,
        model: Model,
        options: &StoryOptions,
        history: &[Message],
    ) -> Result<String, ProviderError>;
}

/// Lets several sessions share one.
#[async_trait]
impl<P: Provider> Provider for Arc<P> {
    async fn story(&self, model: Model, request: &StoryRequest) -> Result<Story, ProviderError> {
        (**self).story(model, request).await
    }

    async fn reply(
        &self,
        model: Model,
        options: &StoryOptions,
        history: &[Message],
    ) -> Result<String, ProviderError> {
        (**self).reply(model, options, history).await
    }
}
