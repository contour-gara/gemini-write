use assert_cmd::assert::Assert;
use assert_cmd::cargo::cargo_bin_cmd;
use gemini_write::DEFAULT_STYLE;
use predicates::prelude::*;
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

async fn run(server: &MockServer, args: &[&str], stdin: impl AsRef<[u8]>) -> Assert {
    run_with_env(Some(TEST_API_KEY), &server.uri(), args, stdin).await
}

async fn run_with_env(
    api_key: Option<&str>,
    base_url: &str,
    args: &[&str],
    stdin: impl AsRef<[u8]>,
) -> Assert {
    let api_key = api_key.map(str::to_string);
    let base_url = base_url.to_string();
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let stdin = stdin.as_ref().to_vec();
    tokio::task::spawn_blocking(move || {
        let mut command = cargo_bin_cmd!("gemini-write");
        match api_key {
            Some(api_key) => command.env(API_KEY_ENV, api_key),
            None => command.env_remove(API_KEY_ENV),
        };
        command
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
async fn ヘッダーと既定のモデル_思考レベル_文体ルールと指示を送る() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/interactions"))
        .and(header("x-goog-api-key", TEST_API_KEY))
        .and(header("api-revision", "2026-05-20"))
        .and(header("content-type", "application/json"))
        .and(body_json(json!({
            "model": "gemini-4-neon",
            "system_instruction": DEFAULT_STYLE,
            "input": "指示",
            "generation_config": { "thinking_level": "low" },
            "store": false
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
            "system_instruction": DEFAULT_STYLE,
            "input": "指示",
            "generation_config": { "thinking_level": "xhigh" },
            "store": false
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
            "generation_config": { "thinking_level": "low" },
            "store": false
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
async fn no_style_を指定するとシステム指示を送らない() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/interactions"))
        .and(body_json(json!({
            "model": "gemini-4-neon",
            "input": "指示",
            "generation_config": { "thinking_level": "low" },
            "store": false
        })))
        .respond_with(respond_text("本文"))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &["--no-style"], "指示")
        .await
        .success()
        .stdout("本文\n");
}

#[tokio::test]
async fn style_と_no_style_を同時に指定するとオプションの誤りにする() {
    run_with_env(
        Some(TEST_API_KEY),
        "http://127.0.0.1:9",
        &["--style", "style.md", "--no-style"],
        "指示",
    )
    .await
    .code(2)
    .stdout("")
    .stderr(predicate::str::contains("--no-style"));
}

#[test]
fn 内蔵の文体ルールは足りない情報の前に置く行を決めている() {
    assert!(DEFAULT_STYLE.contains("「=== 確認したい点 ===」という行"));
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

#[tokio::test]
async fn api_キーの環境変数がなければエラーにする() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(respond_text("本文"))
        .expect(0)
        .mount(&server)
        .await;

    run_with_env(None, &server.uri(), &[], "指示")
        .await
        .failure()
        .stdout("")
        .stderr(
            "gemini-write: 環境変数 GEMINI_WRITE_GEMINI_API_KEY が未設定か空です。\
             Gemini API のキーを設定してください。\n",
        );
}

#[tokio::test]
async fn api_キーの環境変数が空ならエラーにする() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(respond_text("本文"))
        .expect(0)
        .mount(&server)
        .await;

    run_with_env(Some(""), &server.uri(), &[], "指示")
        .await
        .failure()
        .stdout("")
        .stderr(predicates::str::contains("GEMINI_WRITE_GEMINI_API_KEY"));
}

#[tokio::test]
async fn 標準入力が空ならエラーにする() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(respond_text("本文"))
        .expect(0)
        .mount(&server)
        .await;

    for stdin in ["", " \n"] {
        run(&server, &[], stdin).await.failure().stdout("").stderr(
            "gemini-write: 標準入力が空か空白だけです。標準入力から指示を渡してください。\n",
        );
    }
}

#[tokio::test]
async fn 標準入力を_utf_8_として読めなければエラーにする() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(respond_text("本文"))
        .expect(0)
        .mount(&server)
        .await;

    run(&server, &[], [0xff, 0xfe, 0xfd])
        .await
        .failure()
        .stdout("")
        .stderr(predicates::str::starts_with(
            "gemini-write: 標準入力を読めませんでした: ",
        ));
}

#[tokio::test]
async fn 文体ルールのファイルを読めなければエラーにする() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(respond_text("本文"))
        .expect(0)
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.md");
    let missing = missing.to_str().unwrap();

    run(&server, &["--style", missing], "指示")
        .await
        .failure()
        .stdout("")
        .stderr(predicates::str::starts_with(format!(
            "gemini-write: 文体ルールのファイル {missing} を読めませんでした: "
        )));
}

#[tokio::test]
async fn _429_以外の_4xx_は再試行せずステータスコードとレスポンス本文を出す() {
    let server = MockServer::start().await;
    let body = r#"{"error":{"code":400,"message":"invalid thinking_level"}}"#;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_string(body))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &["--level", "extreme"], "指示")
        .await
        .failure()
        .stdout("")
        .stderr(format!(
            "gemini-write: Gemini API がステータスコード 400 でエラーを返しました。\n{body}\n"
        ));
}

#[tokio::test]
async fn _429_なら再試行し_何回目の再試行かと理由を標準エラー出力に出す() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "0"))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(respond_text("本文"))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .success()
        .stdout("本文\n")
        .stderr(
            "gemini-write: HTTP ステータス 429 が返ったため、0 秒後に再試行します。\
             2 回中 1 回目です。\n",
        );
}

#[tokio::test]
async fn retry_after_が_timeout_より長ければ待たずにエラーにする() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "2")
                .set_body_string("quota exceeded"),
        )
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &["--timeout", "1"], "指示")
        .await
        .code(1)
        .stdout("")
        .stderr(
            "gemini-write: Gemini API が HTTP ステータス 429 を返し、\
             Retry-After ヘッダーで 2 秒の待機を指定しました。\
             --timeout の 1 秒より長いため、待たずに終了します。\nquota exceeded\n",
        );
}

#[tokio::test]
async fn タイムアウトしたら再試行せずにタイムアウトしたことを伝える() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(respond_text("本文").set_delay(std::time::Duration::from_secs(3)))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &["--timeout", "1"], "指示")
        .await
        .failure()
        .stdout("")
        .stderr(
            "gemini-write: 1 秒待っても応答がありませんでした。\
             --timeout で待ち時間を延長できます。\n",
        );
}

#[tokio::test]
async fn 通信エラーなら再試行せずにエラーにする() {
    let closed_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    run_with_env(
        Some(TEST_API_KEY),
        &format!("http://127.0.0.1:{closed_port}"),
        &[],
        "指示",
    )
    .await
    .failure()
    .stdout("")
    .stderr(predicates::str::starts_with(
        "gemini-write: Gemini API に接続できませんでした: ",
    ))
    .stderr(predicates::str::contains("再試行").not());
}

#[tokio::test]
async fn 最後のステップに本文がなければレスポンス本文を出してエラーにする() {
    let server = MockServer::start().await;
    let body =
        r#"{"id":"v1_test","status":"completed","steps":[{"type":"thought","signature":"sig"}]}"#;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .failure()
        .stdout("")
        .stderr(format!(
            "gemini-write: レスポンスから本文を取り出せませんでした。\n{body}\n"
        ));
}

#[tokio::test]
async fn 最後のステップにテキストのブロックがなければレスポンス本文を出してエラーにする() {
    let server = MockServer::start().await;
    let body = r#"{"id":"v1_test","status":"completed","steps":[{"type":"model_output","content":[{"type":"image","uri":"https://example.com/a.png","mime_type":"image/png"}]}]}"#;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .failure()
        .stdout("")
        .stderr(format!(
            "gemini-write: レスポンスから本文を取り出せませんでした。\n{body}\n"
        ));
}

#[tokio::test]
async fn status_が_completed_以外なら本文を標準出力に出さずエラーにする() {
    for response in [
        json!({ "id": "v1_test", "status": "incomplete", "steps": [model_output("途中で切れた本文")] }),
        json!({ "id": "v1_test", "status": "failed", "steps": [model_output("途中で切れた本文")] }),
        json!({ "id": "v1_test", "status": "failed" }),
    ] {
        let server = MockServer::start().await;
        let status = response["status"].as_str().unwrap();
        let body = response.to_string();
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(body.as_str()))
            .expect(1)
            .mount(&server)
            .await;

        run(&server, &[], "指示")
            .await
            .code(1)
            .stdout("")
            .stderr(format!(
                "gemini-write: Gemini API の生成が正常に終わりませんでした。\
                 応答の status が {status} だったため、本文は標準出力に出していません。\n{body}\n"
            ));
    }
}

#[tokio::test]
async fn status_がなければレスポンス本文を出してエラーにする() {
    let server = MockServer::start().await;
    let body = r#"{"id":"v1_test","steps":[{"type":"model_output","content":[{"type":"text","text":"本文"}]}]}"#;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .failure()
        .stdout("")
        .stderr(format!(
            "gemini-write: レスポンスから本文を取り出せませんでした。\n{body}\n"
        ));
}

#[tokio::test]
async fn steps_がないか空ならレスポンス本文を出してエラーにする() {
    for body in [
        r#"{"id":"v1_test","status":"completed"}"#,
        r#"{"id":"v1_test","status":"completed","steps":[]}"#,
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string(body))
            .expect(1)
            .mount(&server)
            .await;

        run(&server, &[], "指示")
            .await
            .failure()
            .stdout("")
            .stderr(format!(
                "gemini-write: レスポンスから本文を取り出せませんでした。\n{body}\n"
            ));
    }
}

#[tokio::test]
async fn レスポンスが_json_でなければレスポンス本文を出してエラーにする() {
    let server = MockServer::start().await;
    let body = "<html>Service Unavailable</html>";
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .failure()
        .stdout("")
        .stderr(format!(
            "gemini-write: レスポンスから本文を取り出せませんでした。\n{body}\n"
        ));
}

#[tokio::test]
async fn version_でバージョンを表示する() {
    run_with_env(Some(TEST_API_KEY), "http://127.0.0.1:9", &["--version"], "")
        .await
        .success()
        .stdout(format!("gemini-write {}\n", env!("CARGO_PKG_VERSION")));
}

#[tokio::test]
async fn help_にオプションの説明と既定値を表示する() {
    let assert = run_with_env(Some(TEST_API_KEY), "http://127.0.0.1:9", &["--help"], "")
        .await
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    for expected in [
        "標準入力から受け取った指示で Gemini API に文章を生成させ、本文だけを標準出力へ出す",
        "--model <MODEL>",
        "使うモデルの名前 [default: gemini-4-neon]",
        "--level <LEVEL>",
        "思考レベルで、モデルごとに指定できる値が異なり、値は検証せずそのまま API へ渡す [default: low]",
        "--style <FILE>",
        "システム指示として送る文体ルールファイルのパスで、省略時は内蔵の文体ルールを送る",
        "--no-style",
        "--style と同時に指定できず、文体ルールを送らずに生成する",
        "--timeout <SECONDS>",
        "1 回のリクエストのタイムアウト秒数で、Retry-After で待つ秒数の上限も兼ねる [default: 180]",
    ] {
        assert!(stdout.contains(expected), "{stdout}");
    }
}

#[tokio::test]
async fn ベース_url_の末尾に_スラッシュがあっても同じ_url_に送る() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/interactions"))
        .respond_with(respond_text("本文"))
        .expect(1)
        .mount(&server)
        .await;

    run_with_env(
        Some(TEST_API_KEY),
        &format!("{}/", server.uri()),
        &[],
        "指示",
    )
    .await
    .success()
    .stdout("本文\n");
}

#[tokio::test]
async fn 本文が改行で終わっていれば改行を足さずに出す() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(respond_text("一行目\n二行目\n"))
        .expect(1)
        .mount(&server)
        .await;

    run(&server, &[], "指示")
        .await
        .success()
        .stdout("一行目\n二行目\n");
}
