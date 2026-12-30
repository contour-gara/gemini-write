use std::fmt;
use std::time::Duration;

use serde_json::{Value, json};

pub const DEFAULT_BASE_URL: &str = "https://generativelanguage.googleapis.com";
pub const API_VERSION: &str = "v1beta";
pub const API_REVISION: &str = "2026-05-20";
pub const DEFAULT_MODEL: &str = "gemini-4-neon";
pub const DEFAULT_LEVEL: &str = "low";
pub const DEFAULT_STYLE: &str = include_str!("style.md");
pub const GUIDE: &str = include_str!("guide.md");
pub const DEFAULT_TIMEOUT_SECS: u64 = 180;
pub const RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(4)];
pub const MAX_RETRIES: usize = RETRY_DELAYS.len();

pub struct Api<'a> {
    pub base_url: &'a str,
    pub api_key: &'a str,
    pub timeout: Duration,
}

pub struct Prompt<'a> {
    pub model: &'a str,
    pub level: &'a str,
    pub system_instruction: Option<&'a str>,
    pub input: &'a str,
}

#[derive(Debug)]
pub struct Generated {
    pub text: String,
    pub usage: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Retry {
    pub attempt: usize,
    pub status: u16,
    pub delay: Duration,
}

impl fmt::Display for Retry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "HTTP ステータス {status} が返ったため、{delay} 秒後に再試行します。{MAX_RETRIES} 回中 {attempt} 回目です。",
            status = self.status,
            delay = self.delay.as_secs(),
            attempt = self.attempt
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Status {
        status: u16,
        body: String,
    },
    RetryAfterTooLong {
        status: u16,
        retry_after: Duration,
        timeout: Duration,
        body: String,
    },
    Timeout(Duration),
    Connection(String),
    NotCompleted {
        status: String,
        body: String,
    },
    NoText {
        body: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Status { status, body } => write!(
                f,
                "Gemini API がステータスコード {status} でエラーを返しました。\n{body}"
            ),
            Error::RetryAfterTooLong {
                status,
                retry_after,
                timeout,
                body,
            } => write!(
                f,
                "Gemini API が HTTP ステータス {status} を返し、Retry-After ヘッダーで {retry_after} 秒の待機を指定しました。--timeout の {timeout} 秒より長いため、待たずに終了します。\n{body}",
                retry_after = retry_after.as_secs(),
                timeout = timeout.as_secs()
            ),
            Error::Timeout(timeout) => write!(
                f,
                "{secs} 秒待っても応答がありませんでした。--timeout で待ち時間を延長できます。",
                secs = timeout.as_secs()
            ),
            Error::Connection(reason) => {
                write!(f, "Gemini API に接続できませんでした: {reason}。")
            }
            Error::NotCompleted { status, body } => write!(
                f,
                "Gemini API の生成が正常に終わりませんでした。応答の status が {status} だったため、本文は標準出力に出していません。\n{body}"
            ),
            Error::NoText { body } => {
                write!(f, "レスポンスから本文を取り出せませんでした。\n{body}")
            }
        }
    }
}

pub fn generate(
    api: &Api,
    prompt: &Prompt,
    mut on_retry: impl FnMut(&Retry),
) -> Result<Generated, Error> {
    let client = reqwest::blocking::Client::builder()
        .timeout(api.timeout)
        .build()
        .map_err(|err| transport_error(err, api))?;
    let body = request_body(prompt);
    let mut delays = RETRY_DELAYS.iter().enumerate();
    loop {
        let reply = send(&client, api, &body)?;
        if reply.status.is_success() {
            return parse_response(reply.body);
        }
        if is_retryable(reply.status)
            && let Some((index, default_delay)) = delays.next()
        {
            let delay = match reply.retry_after {
                Some(retry_after) if retry_after > api.timeout => {
                    return Err(Error::RetryAfterTooLong {
                        status: reply.status.as_u16(),
                        retry_after,
                        timeout: api.timeout,
                        body: reply.body,
                    });
                }
                Some(retry_after) => retry_after,
                None => *default_delay,
            };
            on_retry(&Retry {
                attempt: index + 1,
                status: reply.status.as_u16(),
                delay,
            });
            continue;
        }
        return Err(Error::Status {
            status: reply.status.as_u16(),
            body: reply.body,
        });
    }
}

struct Reply {
    status: reqwest::StatusCode,
    retry_after: Option<Duration>,
    body: String,
}

fn send(client: &reqwest::blocking::Client, api: &Api, body: &Value) -> Result<Reply, Error> {
    let response = client
        .post(format!(
            "{}/{API_VERSION}/interactions",
            api.base_url.trim_end_matches('/')
        ))
        .header("x-goog-api-key", api.api_key)
        .header("Api-Revision", API_REVISION)
        .json(body)
        .send()
        .map_err(|err| transport_error(err, api))?;
    Ok(Reply {
        status: response.status(),
        retry_after: retry_after(response.headers()),
        body: response.text().map_err(|err| transport_error(err, api))?,
    })
}

fn transport_error(err: reqwest::Error, api: &Api) -> Error {
    if err.is_timeout() {
        return Error::Timeout(api.timeout);
    }
    let mut reason = err.to_string();
    let mut source = std::error::Error::source(&err);
    while let Some(cause) = source {
        reason.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    Error::Connection(reason)
}

fn is_retryable(status: reqwest::StatusCode) -> bool {
    status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let seconds = headers.get(reqwest::header::RETRY_AFTER)?.to_str().ok()?;
    seconds.trim().parse().ok().map(Duration::from_secs)
}

fn request_body(prompt: &Prompt) -> Value {
    let mut body = json!({
        "model": prompt.model,
        "input": prompt.input,
        "generation_config": { "thinking_level": prompt.level },
        "store": false,
    });
    if let Some(system_instruction) = prompt.system_instruction {
        body["system_instruction"] = json!(system_instruction);
    }
    body
}

fn parse_response(body: String) -> Result<Generated, Error> {
    let response: Value = serde_json::from_str(&body).unwrap_or_default();
    let generated = match response["status"].as_str() {
        Some("completed") => extract_text(&response).map(|text| Generated {
            text,
            usage: summarize_usage(&response["usage"]),
        }),
        Some(status) => {
            return Err(Error::NotCompleted {
                status: status.to_string(),
                body,
            });
        }
        None => None,
    };
    generated.ok_or(Error::NoText { body })
}

fn extract_text(response: &Value) -> Option<String> {
    let last_step = response["steps"].as_array()?.last()?;
    let texts: Vec<&str> = last_step["content"]
        .as_array()?
        .iter()
        .filter_map(|block| block["text"].as_str())
        .collect();
    (!texts.is_empty()).then(|| texts.concat())
}

fn summarize_usage(usage: &Value) -> Option<String> {
    let counts: Vec<String> = usage
        .as_object()?
        .iter()
        .filter_map(|(name, count)| Some(format!("{name}={}", count.as_u64()?)))
        .collect();
    (!counts.is_empty()).then(|| counts.join(" "))
}
