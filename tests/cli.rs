use assert_cmd::assert::Assert;
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const API_KEY_ENV: &str = "GEMINI_WRITE_GEMINI_API_KEY";
const BASE_URL_ENV: &str = "GEMINI_WRITE_BASE_URL";
const TEST_API_KEY: &str = "test-api-key";

fn interaction(steps: Value) -> Value {
    json!({ "id": "v1_test", "status": "completed", "steps": steps })
}

fn model_output(text: &str) -> Value {
    json!({ "type": "model_output", "content": [{ "type": "text", "text": text }] })
}

async fn run(server: &MockServer, args: &[&str], stdin: &str) -> Assert {
    let base_url = server.uri();
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let stdin = stdin.to_string();
    tokio::task::spawn_blocking(move || {
        cargo_bin_cmd!("gemini-write")
            .env(API_KEY_ENV, TEST_API_KEY)
            .env(BASE_URL_ENV, base_url)
            .args(args)
            .write_stdin(stdin)
            .assert()
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn 最後のステップの本文を標準出力に出して成功する() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/interactions"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(interaction(json!([model_output("生成された本文")]))),
        )
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .success()
        .stdout("生成された本文\n");
}
