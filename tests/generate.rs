use std::time::Duration;

use gemini_write::{Api, Error, Generated, Prompt, Retry};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn generate(server: &MockServer) -> (Result<Generated, Error>, Vec<Retry>) {
    let base_url = server.uri();
    tokio::task::spawn_blocking(move || {
        let api = Api {
            base_url: &base_url,
            api_key: "test-api-key",
            timeout: Duration::from_secs(10),
        };
        let prompt = Prompt {
            model: "gemini-4-neon",
            level: "low",
            system_instruction: None,
            input: "指示",
        };
        let mut retries = Vec::new();
        let result = gemini_write::generate(&api, &prompt, |retry| retries.push(retry.clone()));
        (result, retries)
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn _5xx_が続けば_2_回まで再試行して最後のステータスコードと本文を返す() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503).set_body_string("unavailable"))
        .up_to_n_times(2)
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500).set_body_string("internal"))
        .expect(1)
        .mount(&server)
        .await;

    let (result, retries) = generate(&server).await;

    assert_eq!(
        result.unwrap_err(),
        Error::Status {
            status: 500,
            body: "internal".to_string()
        }
    );
    let statuses: Vec<u16> = retries.iter().map(|retry| retry.status).collect();
    assert_eq!(statuses, [503, 503]);
}

#[tokio::test]
async fn retry_after_がなければ_1_回目は_2_秒_2_回目は_4_秒待つ() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503))
        .expect(3)
        .mount(&server)
        .await;

    let (_, retries) = generate(&server).await;

    let delays: Vec<Duration> = retries.iter().map(|retry| retry.delay).collect();
    assert_eq!(delays, [Duration::from_secs(2), Duration::from_secs(4)]);
}

#[tokio::test]
async fn retry_after_ヘッダーがあればその秒数だけ待つ() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503).insert_header("Retry-After", "7"))
        .expect(3)
        .mount(&server)
        .await;

    let (_, retries) = generate(&server).await;

    let delays: Vec<Duration> = retries.iter().map(|retry| retry.delay).collect();
    assert_eq!(delays, [Duration::from_secs(7), Duration::from_secs(7)]);
}
