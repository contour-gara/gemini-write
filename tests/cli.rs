use assert_cmd::assert::Assert;
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path};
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

fn respond_text(text: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(interaction(json!([model_output(text)])))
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
        .respond_with(respond_text("生成された本文"))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .success()
        .stdout("生成された本文\n");
}

#[tokio::test]
async fn ヘッダーと既定のモデル_思考レベルと指示を送る() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/interactions"))
        .and(header("x-goog-api-key", TEST_API_KEY))
        .and(header("api-revision", "2026-05-20"))
        .and(header("content-type", "application/json"))
        .and(body_json(json!({
            "model": "gemini-4-neon",
            "input": "指示",
            "generation_config": { "thinking_level": "low" }
        })))
        .respond_with(respond_text("本文"))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示").await.success().stdout("本文\n");
}

#[tokio::test]
async fn モデルと思考レベルを指定するとその値を送る() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/interactions"))
        .and(body_json(json!({
            "model": "gemini-4-hydrogen",
            "input": "指示",
            "generation_config": { "thinking_level": "xhigh" }
        })))
        .respond_with(respond_text("本文"))
        .expect(1)
        .mount(&server)
        .await;

    run(
        &server,
        &["--model", "gemini-4-hydrogen", "--level", "xhigh"],
        "指示",
    )
    .await
    .success()
    .stdout("本文\n");
}

#[tokio::test]
async fn 文体ルールのファイルの中身をシステム指示として送る() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/interactions"))
        .and(body_json(json!({
            "model": "gemini-4-neon",
            "system_instruction": "です・ます調で書く。\n",
            "input": "指示",
            "generation_config": { "thinking_level": "low" }
        })))
        .respond_with(respond_text("本文"))
        .expect(1)
        .mount(&server)
        .await;
    let style = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(style.path(), "です・ます調で書く。\n").unwrap();

    run(
        &server,
        &["--style", style.path().to_str().unwrap()],
        "指示",
    )
    .await
    .success()
    .stdout("本文\n");
}

#[tokio::test]
async fn 最後のステップに複数のテキストがあればつなげて出す() {
    let server = MockServer::start().await;
    let step = json!({
        "type": "model_output",
        "content": [
            { "type": "text", "text": "前半の文。" },
            { "type": "text", "text": "後半の文。" }
        ]
    });
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(interaction(json!([step]))))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .success()
        .stdout("前半の文。後半の文。\n");
}

#[tokio::test]
async fn 思考のステップが前にあっても最後のステップの本文だけを出す() {
    let server = MockServer::start().await;
    let thought = json!({
        "type": "thought",
        "signature": "sig",
        "summary": [{ "type": "text", "text": "考えている内容" }]
    });
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(interaction(json!([thought, model_output("本文")]))),
        )
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示").await.success().stdout("本文\n");
}

#[tokio::test]
async fn 使用トークン数を標準エラー出力に出す() {
    let server = MockServer::start().await;
    let mut response = interaction(json!([model_output("本文")]));
    response["usage"] = json!({
        "total_input_tokens": 7,
        "total_output_tokens": 23,
        "total_thought_tokens": 49,
        "total_tokens": 79,
        "input_tokens_by_modality": [{ "modality": "text", "tokens": 7 }]
    });
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .success()
        .stdout("本文\n")
        .stderr(
            "使用トークン数: total_input_tokens=7 total_output_tokens=23 \
             total_thought_tokens=49 total_tokens=79\n",
        );
}
