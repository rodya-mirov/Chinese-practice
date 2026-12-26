//! Stories and replies from a model, through OpenRouter's chat completions API.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::prompts::{STORY_REQUEST, SYSTEM_PROMPT, TEXT_DESCRIPTION, TITLE_DESCRIPTION, premise};
use crate::{
    Action, ApiKey, Context, Expense, KeyStore, Message, Model, Provider, ProviderError, Sender,
    SpendingLog, Story,
};

const BASE_URL: &str = "https://openrouter.ai/api/v1";
const TIMEOUT: Duration = Duration::from_secs(120);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Includes reasoning, which is why it is far above the length of a story.
const MAX_TOKENS: u32 = 8000;
/// The least that is still on. The model decides whether to use it. See `docs/DESIGN.md`.
const REASONING_EFFORT: &str = "low";

pub struct OpenRouterProvider {
    http: reqwest::Client,
    base_url: String,
    keys: Arc<dyn KeyStore>,
    spending: Option<Arc<SpendingLog>>,
    context: Context,
}

impl OpenRouterProvider {
    /// Costs are recorded in `spending`, as belonging to `context`.
    pub fn new(keys: Arc<dyn KeyStore>, spending: Arc<SpendingLog>, context: Context) -> Self {
        Self {
            context,
            ..Self::with(keys, Some(spending), BASE_URL.into(), TIMEOUT)
        }
    }

    fn with(
        keys: Arc<dyn KeyStore>,
        spending: Option<Arc<SpendingLog>>,
        base_url: String,
        timeout: Duration,
    ) -> Self {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .expect("the HTTP client's settings are fixed and valid");
        Self {
            http,
            base_url,
            keys,
            spending,
            context: Context::ActualUsage,
        }
    }

    async fn key(&self) -> Result<ApiKey, Failure> {
        let keys = self.keys.clone();
        tokio::task::spawn_blocking(move || keys.load())
            .await
            .map_err(|_| Failure::Keychain("The Keychain check stopped unexpectedly.".into()))?
            .map_err(|error| Failure::Keychain(error.to_string()))?
            .ok_or(Failure::NoKey)
    }

    /// A failure here is only logged, because the user should still get what they paid for.
    async fn record(&self, model: Model, action: Action, cost: Option<f64>) {
        let Some(spending) = self.spending.clone() else {
            return;
        };
        let expense = Expense {
            at: Utc::now(),
            cost,
            model: model.id.into(),
            action: action.name().into(),
            context: self.context.name().into(),
        };
        match tokio::task::spawn_blocking(move || spending.add(&expense)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => log::error!("The cost of a request wasn’t recorded. {error}"),
            Err(_) => log::error!("The cost of a request wasn’t recorded."),
        }
    }

    /// Sends the conversation and returns the model's text.
    async fn complete(
        &self,
        model: Model,
        action: Action,
        messages: Vec<Value>,
        response_format: Option<Value>,
    ) -> Result<String, ProviderError> {
        let result = self.request(model, action, messages, response_format).await;
        // Failures are named, not quoted, because OpenRouter's own text could repeat the request.
        if let Err(failure) = &result {
            log::warn!("{}: failed: {}", model.id, failure.name());
        }
        result.map_err(|failure| ProviderError(failure.to_string()))
    }

    async fn request(
        &self,
        model: Model,
        action: Action,
        messages: Vec<Value>,
        response_format: Option<Value>,
    ) -> Result<String, Failure> {
        let key = self.key().await?;
        let mut body = json!({
            "model": model.id,
            "messages": messages,
            "max_tokens": MAX_TOKENS,
            "reasoning": { "effort": REASONING_EFFORT },
        });
        if let Some(format) = response_format {
            body["response_format"] = format;
            // Skip any host of the model that would ignore the format.
            body["provider"] = json!({ "require_parameters": true });
        }

        let request = self
            .http
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(key.expose())
            .json(&body);
        let answer = async {
            let response = request.send().await?;
            Ok((response.status(), response.bytes().await?))
        };
        let (status, bytes) = match answer.await {
            Ok(answer) => answer,
            Err(error) => {
                let error: reqwest::Error = error;
                // Once connected, the model may have done the work without us hearing back.
                if !error.is_connect() {
                    self.record(model, action, None).await;
                }
                return Err(error.into());
            }
        };
        let parsed = serde_json::from_slice::<Completion>(&bytes);

        // Before looking for errors, because an unusable answer still costs money.
        let cost = match &parsed {
            Ok(completion) => completion.usage.as_ref().and_then(|usage| usage.cost),
            Err(_) => None,
        };
        // OpenRouter doesn't charge for a refusal, so one without a cost is nothing to record.
        let refused = !status.is_success()
            || parsed.as_ref().is_ok_and(|completion| {
                completion.error.is_some()
                    && completion.choices.is_empty()
                    && completion.usage.is_none()
            });
        if cost.is_some() || !refused {
            self.record(model, action, cost).await;
        }

        if !status.is_success() {
            let error = parsed.ok().and_then(|completion| completion.error);
            return Err(Failure::from_api(status.as_u16(), error, &key));
        }
        let completion = parsed.map_err(|_| Failure::Malformed)?;
        if let Some(usage) = &completion.usage {
            let count = |tokens: Option<u64>| tokens.map_or("?".into(), |n| n.to_string());
            let reasoning = usage
                .completion_tokens_details
                .as_ref()
                .and_then(|details| details.reasoning_tokens);
            log::info!(
                "{}: {} tokens in, {} out ({} reasoning), {}",
                completion.model.as_deref().unwrap_or(model.id),
                count(usage.prompt_tokens),
                count(usage.completion_tokens),
                count(reasoning),
                usage
                    .cost
                    .map_or("cost unknown".into(), |cost| format!("${cost:.6}")),
            );
        }
        // Errors while the model is writing arrive with a 200 status, in either place.
        if let Some(error) = completion.error {
            return Err(Failure::from_api(0, Some(error), &key));
        }
        let choice = completion
            .choices
            .into_iter()
            .next()
            .ok_or(Failure::Malformed)?;
        if let Some(error) = choice.error {
            return Err(Failure::from_api(0, Some(error), &key));
        }
        match choice.finish_reason.as_deref() {
            Some("stop") => {}
            Some("content_filter") => return Err(Failure::Declined),
            Some("error") => return Err(Failure::Unavailable),
            _ => return Err(Failure::CutOff),
        }
        let text = choice
            .message
            .and_then(|message| message.content)
            .unwrap_or_default();
        match text.trim() {
            "" => Err(Failure::Empty),
            text => Ok(text.into()),
        }
    }
}

#[async_trait]
impl Provider for OpenRouterProvider {
    async fn story(&self, model: Model) -> Result<Story, ProviderError> {
        let text = self
            .complete(
                model,
                Action::InitialStory,
                opening_messages(&format!("{STORY_REQUEST}\n\n{}", premise())),
                Some(story_format()),
            )
            .await?;
        parse_story(&text).ok_or_else(|| {
            log::warn!("{}: failed: {}", model.id, Failure::Malformed.name());
            ProviderError(Failure::Malformed.to_string())
        })
    }

    async fn reply(&self, model: Model, history: &[Message]) -> Result<String, ProviderError> {
        let mut messages = opening_messages(STORY_REQUEST);
        messages.extend(history.iter().map(|message| {
            let role = match message.sender {
                Sender::User => "user",
                Sender::App => "assistant",
            };
            json!({ "role": role, "content": message.text })
        }));
        self.complete(model, Action::Conversation, messages, None)
            .await
    }
}

/// What comes before the story, both when asking for it and when replaying the conversation.
fn opening_messages(story_request: &str) -> Vec<Value> {
    vec![
        json!({ "role": "system", "content": SYSTEM_PROMPT }),
        json!({ "role": "user", "content": story_request }),
    ]
}

fn story_format() -> Value {
    json!({
        "type": "json_schema",
        "json_schema": {
            "name": "story",
            "strict": true,
            "schema": {
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": TITLE_DESCRIPTION },
                    "text": {
                        "type": "string",
                        "description": TEXT_DESCRIPTION,
                    },
                },
                "required": ["title", "text"],
                "additionalProperties": false,
            },
        },
    })
}

fn parse_story(json: &str) -> Option<Story> {
    #[derive(Deserialize)]
    struct Written {
        title: String,
        text: String,
    }
    let written: Written = serde_json::from_str(json).ok()?;
    let story = Story {
        title: written.title.trim().into(),
        text: written.text.trim().into(),
    };
    (!story.title.is_empty() && !story.text.is_empty()).then_some(story)
}

/// The messages are shown to the user as they are.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
enum Failure {
    #[error(
        "There is no OpenRouter API key yet. Go back and choose “Settings”, then “API key”, to add one."
    )]
    NoKey,
    #[error("{0}")]
    Keychain(String),
    #[error(
        "OpenRouter didn’t accept the API key. Go back and choose “Settings”, then “API key”, to replace it."
    )]
    KeyRejected,
    #[error(
        "This API key has reached its spending limit. Raise the limit at openrouter.ai/keys, or wait for it to reset."
    )]
    KeyLimit,
    #[error("Your OpenRouter credit has run out. Add more at openrouter.ai/settings/credits.")]
    OutOfCredit,
    #[error("Too many requests just now. Wait a moment, then try again.")]
    RateLimited,
    #[error("Couldn’t reach OpenRouter. Check your internet connection.")]
    Offline,
    #[error("The model took too long to answer.")]
    TimedOut,
    #[error("The model isn’t available right now.")]
    Unavailable,
    #[error("The model declined to answer that.")]
    Declined,
    #[error("The model’s answer was cut off.")]
    CutOff,
    #[error("The model sent back an empty answer.")]
    Empty,
    #[error("The answer came back in a form the app can’t read.")]
    Malformed,
    #[error("OpenRouter refused the request ({code}): {message}")]
    Other { code: u16, message: String },
}

impl Failure {
    /// `status` is the HTTP status, used when the error doesn't carry a code of its own.
    fn from_api(status: u16, error: Option<ApiError>, key: &ApiKey) -> Self {
        let error = error.unwrap_or_default();
        let code = error.code.as_ref().and_then(Value::as_u64);
        let code = code
            .and_then(|code| u16::try_from(code).ok())
            .unwrap_or(status);
        let detail = |name: &str| {
            let metadata = error.metadata.as_ref()?;
            metadata[name].as_str()
        };
        if let (403, Some("refusal" | "content_policy_violation")) = (code, detail("error_type")) {
            return Self::Declined;
        }
        match (code, detail("limit_source")) {
            (402 | 403, Some("openrouter_key_limit")) => Self::KeyLimit,
            // Recent requests are still being charged. It clears by itself.
            (402, Some("openrouter_in_flight_budget")) => Self::RateLimited,
            (401, _) => Self::KeyRejected,
            (402, _) => Self::OutOfCredit,
            (408 | 504, _) => Self::TimedOut,
            (429, _) => Self::RateLimited,
            (0 | 500..=599, _) => Self::Unavailable,
            _ => Self::Other {
                code,
                message: error
                    .message
                    .unwrap_or_else(|| "no reason given".into())
                    .replace(key.expose(), "(key hidden)"),
            },
        }
    }

    /// For the log.
    fn name(&self) -> String {
        match self {
            Self::NoKey => "no key".into(),
            Self::Keychain(_) => "Keychain error".into(),
            Self::KeyRejected => "key rejected".into(),
            Self::KeyLimit => "key limit reached".into(),
            Self::OutOfCredit => "out of credit".into(),
            Self::RateLimited => "rate limited".into(),
            Self::Offline => "no connection".into(),
            Self::TimedOut => "timed out".into(),
            Self::Unavailable => "model unavailable".into(),
            Self::Declined => "declined".into(),
            Self::CutOff => "cut off".into(),
            Self::Empty => "empty answer".into(),
            Self::Malformed => "unreadable answer".into(),
            Self::Other { code, .. } => format!("refused with code {code}"),
        }
    }
}

impl From<reqwest::Error> for Failure {
    fn from(error: reqwest::Error) -> Self {
        // A connection that times out means no network, not a slow model.
        if error.is_timeout() && !error.is_connect() {
            Self::TimedOut
        } else {
            Self::Offline
        }
    }
}

#[derive(Deserialize)]
struct Completion {
    model: Option<String>,
    #[serde(default)]
    choices: Vec<Choice>,
    usage: Option<Usage>,
    error: Option<ApiError>,
}

#[derive(Deserialize)]
struct Choice {
    message: Option<Written>,
    finish_reason: Option<String>,
    error: Option<ApiError>,
}

#[derive(Deserialize)]
struct Written {
    content: Option<String>,
}

#[derive(Deserialize)]
struct Usage {
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
    completion_tokens_details: Option<OutputDetails>,
    /// In US dollars.
    cost: Option<f64>,
}

#[derive(Deserialize)]
struct OutputDetails {
    reasoning_tokens: Option<u64>,
}

#[derive(Default, Deserialize)]
struct ApiError {
    /// Usually a number, but upstream errors aren't always tidy.
    code: Option<Value>,
    message: Option<String>,
    metadata: Option<Value>,
}

#[cfg(test)]
mod tests;
