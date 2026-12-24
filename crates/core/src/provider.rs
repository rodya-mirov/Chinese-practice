use async_trait::async_trait;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Story {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sender {
    User,
    App,
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
    async fn story(&self) -> Result<Story, ProviderError>;

    /// `history` ends with the user's newest message.
    async fn reply(&self, history: &[Message]) -> Result<String, ProviderError>;
}
