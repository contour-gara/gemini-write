use std::time::Duration;

use gemini_write::{Api, Error, Generated, Prompt, Retry};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn generate(server: &MockServer) -> (Result<Generated, Error>, Vec<Retry>) {
    generate_with_timeout(server, Duration::from_secs(10)).await
}

async fn generate_with_timeout(
    server: &MockServer,
    timeout: Duration,
) -> (Result<Generated, Error>, Vec<Retry>) {
    let base_url = server.uri();
    tokio::task::spawn_blocking(move || {
        let api = Api {
            base_url: &base_url,
            api_key: "test-api-key",
            timeout,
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

async fn retry_delays(response: ResponseTemplate, timeout: Duration) -> Vec<Duration> {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(response)
        .expect(3)
        .mount(&server)
        .await;
    let (_, retries) = generate_with_timeout(&server, timeout).await;
    retries.iter().map(|retry| retry.delay).collect()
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
    let response = ResponseTemplate::new(503);

    let delays = retry_delays(response, Duration::from_secs(10)).await;

    assert_eq!(delays, [Duration::from_secs(2), Duration::from_secs(4)]);
}

#[tokio::test]
async fn retry_after_がなければ既定の待ち時間が_timeout_より長くても待つ() {
    let response = ResponseTemplate::new(503);

    let delays = retry_delays(response, Duration::from_secs(1)).await;

    assert_eq!(delays, [Duration::from_secs(2), Duration::from_secs(4)]);
}

#[tokio::test]
async fn retry_after_ヘッダーがあればその秒数だけ待つ() {
    let response = ResponseTemplate::new(503).insert_header("Retry-After", "7");

    let delays = retry_delays(response, Duration::from_secs(10)).await;

    assert_eq!(delays, [Duration::from_secs(7), Duration::from_secs(7)]);
}

#[tokio::test]
async fn retry_after_が_timeout_と同じなら待つ() {
    let response = ResponseTemplate::new(503).insert_header("Retry-After", "7");

    let delays = retry_delays(response, Duration::from_secs(7)).await;

    assert_eq!(delays, [Duration::from_secs(7), Duration::from_secs(7)]);
}

#[tokio::test]
async fn 再試行のあとの_retry_after_が_timeout_より長ければ_そこで終了する() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "11")
                .set_body_string("quota exceeded"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let (result, retries) = generate(&server).await;

    assert_eq!(
        result.unwrap_err(),
        Error::RetryAfterTooLong {
            status: 429,
            retry_after: Duration::from_secs(11),
            timeout: Duration::from_secs(10),
            body: "quota exceeded".to_string()
        }
    );
    assert_eq!(retries.len(), 1);
}
