use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use super::*;
use crate::Construction;
use crate::history::SavedPrompt;
use crate::{MemoryKeyStore, Sender};

fn standard() -> StoryOptions {
    StoryOptions::default()
}

const KEY: &str = "sk-or-secret";

fn keys() -> Arc<dyn KeyStore> {
    let store = MemoryKeyStore::default();
    store.save(&ApiKey::parse(KEY).unwrap()).unwrap();
    Arc::new(store)
}

fn provider(server: &MockServer) -> OpenRouterProvider {
    OpenRouterProvider::with(keys(), None, server.uri(), Duration::from_secs(5))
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
        "model": Model::DEFAULT.id,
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
    provider(&server)
        .reply(Model::DEFAULT, &standard(), &history)
        .await
        .unwrap_err()
        .0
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
    let request = StoryRequest::new(
        standard(),
        vec!["猫".into()],
        crate::prompts::Premise::original(),
    );
    let story = provider(&server)
        .story(Model::DEFAULT, &request)
        .await
        .unwrap();
    assert_eq!(story.title, "猫");
    assert_eq!(story.text, "我有猫。\n\n猫很好。");

    let body = sent(&server).await;
    assert_eq!(body["model"], "anthropic/claude-sonnet-5.6");
    assert_eq!(body["response_format"]["type"], "json_schema");
    assert_eq!(body["provider"]["require_parameters"], true);
    assert_eq!(body["reasoning"]["effort"], "low");
    let format = &body["response_format"]["json_schema"]["schema"]["properties"];
    assert_eq!(format["title"]["description"], prompts::title_description());
    assert_eq!(format["text"]["description"], prompts::text_description());
    assert_eq!(body["messages"], json!(prompts::for_story(&request)));

    // What is kept with the chat is what was sent.
    let kept = json!(SavedPrompt::new(&request));
    assert_eq!(kept["messages"], body["messages"]);
    assert_eq!(kept["title_description"], format["title"]["description"]);
    assert_eq!(kept["text_description"], format["text"]["description"]);
}

#[tokio::test]
async fn a_story_with_a_construction_says_which_sentence_has_it() {
    let request = StoryRequest {
        construction: Construction::find("jiushi-ye").cloned(),
        ..standard().into()
    };
    for (written, expected) in [
        (
            r#"{"title":"雨","text":"就是下雨，我也去。","construction_sentence":"就是下雨，我也去。"}"#,
            Some("就是下雨，我也去。"),
        ),
        // It is still a story.
        (r#"{"title":"雨","text":"下雨了。"}"#, None),
        (
            r#"{"title":"雨","text":"下雨了。","construction_sentence":["下雨了。"]}"#,
            None,
        ),
    ] {
        let server = serve(answer(written, "stop")).await;
        let story = provider(&server).story(Model::DEFAULT, &request).await;
        assert_eq!(story.unwrap().construction_sentence.as_deref(), expected);

        let body = sent(&server).await;
        let schema = &body["response_format"]["json_schema"]["schema"];
        let required = json!(["title", "text", "construction_sentence"]);
        assert_eq!(schema["required"], required);
        let description = &schema["properties"]["construction_sentence"]["description"];
        assert_eq!(*description, prompts::construction_description());
        let kept = json!(SavedPrompt::new(&request));
        assert_eq!(kept["construction_description"], *description);
    }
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
    let reply = provider(&server)
        .reply(Model::DEFAULT, &standard(), &history)
        .await
        .unwrap();
    assert_eq!(reply, "It means cat.");

    let body = sent(&server).await;
    assert_eq!(
        body["messages"],
        json!(prompts::for_reply(&standard(), &history))
    );
    assert!(body.get("response_format").is_none());
    assert_eq!(body["reasoning"]["effort"], "low");
}

#[tokio::test]
async fn sends_the_settings_of_each_model() {
    for model in Model::ALL {
        let server = serve(answer("fine", "stop")).await;
        let history = [message(Sender::User, "hi")];
        let reply = provider(&server).reply(*model, &standard(), &history).await;
        reply.unwrap();
        let body = sent(&server).await;
        assert_eq!(body["reasoning"]["effort"], model.reasoning, "{}", model.id);
        assert_eq!(body["max_tokens"], model.max_tokens, "{}", model.id);
    }
}

#[tokio::test]
async fn missing_key_says_where_to_add_one() {
    let server = serve(answer("unused", "stop")).await;
    let provider = OpenRouterProvider::with(
        Arc::new(MemoryKeyStore::default()),
        None,
        server.uri(),
        Duration::from_secs(5),
    );
    let error = provider
        .story(Model::DEFAULT, &standard().into())
        .await
        .unwrap_err()
        .0;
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
        let error = provider(&server)
            .story(Model::DEFAULT, &standard().into())
            .await
            .unwrap_err()
            .0;
        assert_eq!(error, Failure::Malformed.to_string());
    }
}

#[tokio::test]
async fn a_slow_answer_times_out() {
    let server = serve(answer("late", "stop").set_delay(Duration::from_secs(5))).await;
    let provider = OpenRouterProvider::with(keys(), None, server.uri(), Duration::from_millis(50));
    let error = provider
        .story(Model::DEFAULT, &standard().into())
        .await
        .unwrap_err()
        .0;
    assert_eq!(error, Failure::TimedOut.to_string());
}

#[tokio::test]
async fn no_connection_is_explained() {
    // Nothing listens on port 1.
    let url = "http://127.0.0.1:1".into();
    let provider = OpenRouterProvider::with(keys(), None, url, Duration::from_secs(5));
    let error = provider
        .story(Model::DEFAULT, &standard().into())
        .await
        .unwrap_err()
        .0;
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
    assert!(
        provider
            .reply(Model::DEFAULT, &standard(), &history)
            .await
            .is_err()
    );
    assert_eq!(
        provider
            .reply(Model::DEFAULT, &standard(), &history)
            .await
            .unwrap(),
        "here"
    );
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
    assert_eq!(
        provider(&server)
            .reply(Model::DEFAULT, &standard(), &history)
            .await
            .unwrap(),
        "here"
    );
}

/// A provider that records its spending, and the record. The folder is deleted when dropped.
fn recording(url: String) -> (OpenRouterProvider, Arc<SpendingLog>, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let log = Arc::new(SpendingLog::new(folder.path().join("spending.sqlite")));
    let timeout = Duration::from_millis(500);
    let provider = OpenRouterProvider::with(keys(), Some(log.clone()), url, timeout);
    (provider, log, folder)
}

#[tokio::test]
async fn records_the_cost_of_stories_and_replies() {
    let server = serve(answer(r#"{"title":"猫","text":"我有猫。"}"#, "stop")).await;
    let (provider, log, _folder) = recording(server.uri());
    let before = Utc::now();
    provider
        .story(Model::DEFAULT, &standard().into())
        .await
        .unwrap();
    provider
        .reply(Model::DEFAULT, &standard(), &[])
        .await
        .unwrap();

    let expenses = log.expenses().unwrap();
    let actions: Vec<_> = expenses.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(actions, ["initial story", "conversation"]);
    for expense in expenses {
        assert_eq!(expense.cost, Some(0.000011));
        assert_eq!(expense.model, "anthropic/claude-sonnet-5.6");
        assert!(before <= expense.at && expense.at <= Utc::now());
    }
}

#[tokio::test]
async fn asks_for_and_records_the_given_model() {
    let server = serve(answer("here", "stop")).await;
    let (provider, log, _folder) = recording(server.uri());
    let model = Model::OTHERS[0];
    provider.reply(model, &standard(), &[]).await.unwrap();
    assert_eq!(sent(&server).await["model"], model.id);
    assert_eq!(log.expenses().unwrap()[0].model, model.id);
}

#[tokio::test]
async fn records_the_context() {
    let server = serve(answer("here", "stop")).await;
    let (mut provider, log, _folder) = recording(server.uri());
    provider
        .reply(Model::DEFAULT, &standard(), &[])
        .await
        .unwrap();
    provider.context = Context::TestUsage;
    provider
        .reply(Model::DEFAULT, &standard(), &[])
        .await
        .unwrap();
    let expenses = log.expenses().unwrap();
    let contexts: Vec<_> = expenses.iter().map(|e| e.context.as_str()).collect();
    assert_eq!(contexts, ["actual usage", "test usage"]);
}

#[tokio::test]
async fn records_the_cost_of_unusable_answers() {
    let charged = Some(0.000011);
    let failed = json!({ "error": { "code": 502 }, "usage": { "cost": 0.000011 } });
    let cases = [
        (answer("not a story", "stop"), charged),
        (answer("", "stop"), charged),
        (answer("half an ans", "length"), charged),
        (answer("", "content_filter"), charged),
        (
            ResponseTemplate::new(200).set_body_json(failed.clone()),
            charged,
        ),
        (ResponseTemplate::new(502).set_body_json(failed), charged),
        (ResponseTemplate::new(200).set_body_string("not json"), None),
        (
            ResponseTemplate::new(200).set_body_json(json!({
                "choices": [{ "message": { "content": "" }, "finish_reason": "stop" }],
            })),
            None,
        ),
        // Too late: the model may have finished, but its cost never arrives.
        (
            answer("late", "stop").set_delay(Duration::from_secs(5)),
            None,
        ),
    ];
    for (index, (response, cost)) in cases.into_iter().enumerate() {
        let server = serve(response).await;
        let (provider, log, _folder) = recording(server.uri());
        provider
            .story(Model::DEFAULT, &standard().into())
            .await
            .unwrap_err();
        let costs: Vec<_> = log.expenses().unwrap().iter().map(|e| e.cost).collect();
        assert_eq!(costs, [cost], "case {index}");
    }
}

#[tokio::test]
async fn records_nothing_for_requests_that_were_turned_away() {
    let error = json!({ "error": { "code": 429, "message": "slow down" } });
    for response in [
        refusal(401, Value::Null),
        refusal(503, Value::Null),
        ResponseTemplate::new(503).set_body_string("<html>"),
        ResponseTemplate::new(200).set_body_json(error),
    ] {
        let server = serve(response).await;
        let (provider, log, _folder) = recording(server.uri());
        provider
            .story(Model::DEFAULT, &standard().into())
            .await
            .unwrap_err();
        assert_eq!(log.expenses().unwrap(), []);
    }
    // Nothing listens on port 1.
    let (provider, log, _folder) = recording("http://127.0.0.1:1".into());
    provider
        .story(Model::DEFAULT, &standard().into())
        .await
        .unwrap_err();
    assert_eq!(log.expenses().unwrap(), []);
}

#[tokio::test]
async fn failing_to_record_does_not_lose_the_answer() {
    let server = serve(answer("here", "stop")).await;
    // A folder can't be opened as a database.
    let folder = tempfile::tempdir().unwrap();
    let log = Arc::new(SpendingLog::new(folder.path()));
    let provider =
        OpenRouterProvider::with(keys(), Some(log), server.uri(), Duration::from_secs(5));
    assert_eq!(
        provider
            .reply(Model::DEFAULT, &standard(), &[])
            .await
            .unwrap(),
        "here"
    );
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
    provider(&server)
        .reply(Model::DEFAULT, &standard(), &history)
        .await
        .unwrap();
    let server = serve(ResponseTemplate::new(400).set_body_json(json!({
        "error": { "code": 400, "message": format!("{KEY} my question") },
    })))
    .await;
    provider(&server)
        .reply(Model::DEFAULT, &standard(), &history)
        .await
        .unwrap_err();

    let logged = LOGGED.take();
    assert!(logged.contains(&format!(
        "{}: 10 tokens in, 20 out (5 reasoning), $0.000011",
        Model::DEFAULT.id
    )));
    assert!(logged.contains("refused with code 400"));
    for private in [KEY, "my question", "the answer"] {
        assert!(!logged.contains(private), "logged {private:?}");
    }
}
