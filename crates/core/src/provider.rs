use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::{Model, StoryOptions};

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

/// The message is shown to the user as it is.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ProviderError(pub String);

/// Whatever writes the stories and replies.
#[async_trait]
pub trait Provider: Send + Sync {
    async fn story(&self, model: Model, options: &StoryOptions) -> Result<Story, ProviderError>;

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
    async fn story(&self, model: Model, options: &StoryOptions) -> Result<Story, ProviderError> {
        (**self).story(model, options).await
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
