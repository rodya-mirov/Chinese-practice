use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use super::*;
use crate::MemoryKeyStore;

const KEY: &str = "sk-or-secret";

fn keys() -> Arc<dyn KeyStore> {
    let store = MemoryKeyStore::default();
    store.save(&ApiKey::parse(KEY).unwrap()).unwrap();
    Arc::new(store)
}

fn provider(server: &MockServer) -> OpenRouterProvider {
    OpenRouterProvider::with(keys(), server.uri(), Duration::from_secs(5))
}

async fn serve(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(header("authorization", format!("Bearer {KEY}")))
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

fn answer(content: &str, finish_reason: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "model": MODEL,
        "choices": [{ "message": { "content": content }, "finish_reason": finish_reason }],
        "usage": {
            "prompt_tokens": 10,
            "completion_tokens": 20,
            "completion_tokens_details": { "reasoning_tokens": 5 },
            "cost": 0.000011,
        },
    }))
}

fn refusal(status: u16, metadata: Value) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_json(json!({
        "error": { "code": status, "message": "from the server", "metadata": metadata },
    }))
}

fn message(sender: Sender, text: &str) -> Message {
    Message {
        sender,
        text: text.into(),
    }
}

async fn reply_error(response: ResponseTemplate) -> String {
    let server = serve(response).await;
    let history = [message(Sender::User, "hi")];
    provider(&server).reply(&history).await.unwrap_err().0
}

async fn sent(server: &MockServer) -> Value {
    let requests: Vec<Request> = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
    requests[0].body_json().unwrap()
}

#[tokio::test]
async fn story_asks_for_and_reads_structured_output() {
    let server = serve(answer(
        r#"{"title":" 猫 ","text":"我有猫。\n\n猫很好。"}"#,
        "stop",
    ))
    .await;
    let story = provider(&server).story().await.unwrap();
    assert_eq!(story.title, "猫");
    assert_eq!(story.text, "我有猫。\n\n猫很好。");

    let body = sent(&server).await;
    assert_eq!(body["model"], "anthropic/claude-haiku-5.5");
    assert_eq!(body["response_format"]["type"], "json_schema");
    assert_eq!(body["provider"]["require_parameters"], true);
    assert_eq!(body["reasoning"]["effort"], "low");
    let request = body["messages"][1]["content"].as_str().unwrap();
    let premise = request.strip_prefix(STORY_REQUEST).unwrap();
    assert!(premise.contains("This time, write about"));
}

#[tokio::test]
async fn reply_sends_the_whole_conversation() {
    let server = serve(answer(" It means cat.\n", "stop")).await;
    let history = [
        message(Sender::App, "猫\n\n我有猫。"),
        message(Sender::User, "first"),
        message(Sender::App, "second"),
        message(Sender::User, "third"),
    ];
    let reply = provider(&server).reply(&history).await.unwrap();
    assert_eq!(reply, "It means cat.");

    let body = sent(&server).await;
    let messages: Vec<_> = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["role"].as_str().unwrap(), m["content"].as_str().unwrap()))
        .collect();
    assert_eq!(
        messages,
        [
            ("system", SYSTEM_PROMPT),
            ("user", STORY_REQUEST),
            ("assistant", "猫\n\n我有猫。"),
            ("user", "first"),
            ("assistant", "second"),
            ("user", "third"),
        ]
    );
    assert!(body.get("response_format").is_none());
    assert_eq!(body["reasoning"]["effort"], "low");
}

#[tokio::test]
async fn missing_key_says_where_to_add_one() {
    let server = serve(answer("unused", "stop")).await;
    let provider = OpenRouterProvider::with(
        Arc::new(MemoryKeyStore::default()),
        server.uri(),
        Duration::from_secs(5),
    );
    let error = provider.story().await.unwrap_err().0;
    assert_eq!(error, Failure::NoKey.to_string());
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn refusals_are_explained() {
    let source = |source: &str| json!({ "limit_source": source });
    let cases = [
        (refusal(401, Value::Null), Failure::KeyRejected),
        (refusal(402, Value::Null), Failure::OutOfCredit),
        (
            refusal(402, source("openrouter_credits")),
            Failure::OutOfCredit,
        ),
        (
            refusal(402, source("openrouter_key_limit")),
            Failure::KeyLimit,
        ),
        (
            refusal(403, source("openrouter_key_limit")),
            Failure::KeyLimit,
        ),
        (
            refusal(402, source("openrouter_in_flight_budget")),
            Failure::RateLimited,
        ),
        (refusal(408, Value::Null), Failure::TimedOut),
        (refusal(429, Value::Null), Failure::RateLimited),
        (refusal(502, Value::Null), Failure::Unavailable),
        // Not from OpenRouter itself, so not JSON.
        (
            ResponseTemplate::new(503).set_body_string("<html>"),
            Failure::Unavailable,
        ),
        (
            refusal(400, Value::Null),
            Failure::Other {
                code: 400,
                message: "from the server".into(),
            },
        ),
        (
            refusal(403, json!({ "error_type": "refusal" })),
            Failure::Declined,
        ),
        (
            refusal(403, json!({ "error_type": "content_policy_violation" })),
            Failure::Declined,
        ),
    ];
    for (response, expected) in cases {
        assert_eq!(reply_error(response).await, expected.to_string());
    }
}

#[tokio::test]
async fn errors_inside_a_successful_response_are_caught() {
    let error = json!({ "code": 429, "message": "slow down" });
    let whole = json!({ "error": error });
    let choice = json!({ "choices": [{
        "message": { "content": "half an ans" }, "finish_reason": "error", "error": error,
    }] });
    for body in [whole, choice] {
        let response = ResponseTemplate::new(200).set_body_json(body);
        assert_eq!(
            reply_error(response).await,
            Failure::RateLimited.to_string()
        );
    }
}

#[tokio::test]
async fn unusable_answers_are_errors() {
    let cases = [
        (answer("", "stop"), Failure::Empty),
        (answer(" \n", "stop"), Failure::Empty),
        (answer("half an ans", "length"), Failure::CutOff),
        (answer("", "content_filter"), Failure::Declined),
        (
            ResponseTemplate::new(200).set_body_string("not json"),
            Failure::Malformed,
        ),
        (
            ResponseTemplate::new(200).set_body_json(json!({})),
            Failure::Malformed,
        ),
    ];
    for (response, expected) in cases {
        assert_eq!(reply_error(response).await, expected.to_string());
    }
}

#[tokio::test]
async fn unusable_stories_are_errors() {
    for content in [
        "从前有一只猫。",
        r#"{"title":"猫"}"#,
        r#"{"title":"猫","text":" "}"#,
    ] {
        let server = serve(answer(content, "stop")).await;
        let error = provider(&server).story().await.unwrap_err().0;
        assert_eq!(error, Failure::Malformed.to_string());
    }
}

#[tokio::test]
async fn a_slow_answer_times_out() {
    let server = serve(answer("late", "stop").set_delay(Duration::from_secs(5))).await;
    let provider = OpenRouterProvider::with(keys(), server.uri(), Duration::from_millis(50));
    let error = provider.story().await.unwrap_err().0;
    assert_eq!(error, Failure::TimedOut.to_string());
}

#[tokio::test]
async fn no_connection_is_explained() {
    // Nothing listens on port 1.
    let url = "http://127.0.0.1:1".into();
    let provider = OpenRouterProvider::with(keys(), url, Duration::from_secs(5));
    let error = provider.story().await.unwrap_err().0;
    assert_eq!(error, Failure::Offline.to_string());
}

#[tokio::test]
async fn trying_again_after_a_failure_works() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(refusal(429, Value::Null))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(answer("here", "stop"))
        .mount(&server)
        .await;
    let provider = provider(&server);
    let history = [message(Sender::User, "hi")];
    assert!(provider.reply(&history).await.is_err());
    assert_eq!(provider.reply(&history).await.unwrap(), "here");
}

#[tokio::test]
async fn the_key_is_removed_from_messages_shown() {
    let response = ResponseTemplate::new(400).set_body_json(json!({
        "error": { "code": 400, "message": format!("bad request from {KEY}") },
    }));
    assert!(!reply_error(response).await.contains(KEY));
}

#[tokio::test]
async fn missing_usage_details_do_not_lose_the_answer() {
    let server = serve(ResponseTemplate::new(200).set_body_json(json!({
        "choices": [{ "message": { "content": "here" }, "finish_reason": "stop" }],
        "usage": { "prompt_tokens": null },
    })))
    .await;
    let history = [message(Sender::User, "hi")];
    assert_eq!(provider(&server).reply(&history).await.unwrap(), "here");
}

thread_local! {
    static LOGGED: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Keeps each test's messages apart, since every test runs on its own thread.
struct Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        LOGGED.with_borrow_mut(|logged| *logged += &format!("{}\n", record.args()));
    }

    fn flush(&self) {}
}

#[tokio::test]
async fn logs_the_cost_but_not_the_key_or_the_conversation() {
    log::set_logger(&Capture).unwrap();
    // Everything, including what the HTTP libraries log.
    log::set_max_level(log::LevelFilter::Trace);

    let history = [message(Sender::User, "my question")];
    let server = serve(answer("the answer", "stop")).await;
    provider(&server).reply(&history).await.unwrap();
    let server = serve(ResponseTemplate::new(400).set_body_json(json!({
        "error": { "code": 400, "message": format!("{KEY} my question") },
    })))
    .await;
    provider(&server).reply(&history).await.unwrap_err();

    let logged = LOGGED.take();
    assert!(logged.contains(&format!(
        "{MODEL}: 10 tokens in, 20 out (5 reasoning), $0.000011"
    )));
    assert!(logged.contains("refused with code 400"));
    for private in [KEY, "my question", "the answer"] {
        assert!(!logged.contains(private), "logged {private:?}");
    }
}
