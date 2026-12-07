use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::Parser;

use gemini_write::{
    Api, DEFAULT_BASE_URL, DEFAULT_LEVEL, DEFAULT_MODEL, DEFAULT_TIMEOUT_SECS, Prompt,
};

const API_KEY_ENV: &str = "GEMINI_WRITE_GEMINI_API_KEY";
const BASE_URL_ENV: &str = "GEMINI_WRITE_BASE_URL";

#[derive(Parser)]
#[command(
    version,
    about = "標準入力から指示を受け取り、Gemini API で文章を生成して本文だけを標準出力に出す"
)]
struct Cli {
    #[arg(long, default_value = DEFAULT_MODEL, help = "使用するモデル名")]
    model: String,

    #[arg(
        long,
        default_value = DEFAULT_LEVEL,
        help = "思考レベル。指定できる値はモデルによって異なり、CLI は検証せずそのまま API に送る"
    )]
    level: String,

    #[arg(
        long,
        value_name = "FILE",
        help = "文体ルールを書いたファイルのパス。中身をシステム指示として送り、省略時は送らない"
    )]
    style: Option<PathBuf>,

    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = DEFAULT_TIMEOUT_SECS,
        help = "1 回のリクエストのタイムアウト秒数"
    )]
    timeout: u64,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let base_url = base_url(std::env::var(BASE_URL_ENV).ok());
    let api_key = std::env::var(API_KEY_ENV)
        .ok()
        .filter(|key| !key.is_empty());
    match run(&cli, api_key.as_deref(), &base_url) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("gemini-write: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: &Cli, api_key: Option<&str>, base_url: &str) -> Result<(), String> {
    let api_key = api_key.ok_or_else(|| {
        format!(
            "環境変数 {API_KEY_ENV} が設定されていません。Gemini API のキーを設定してください。"
        )
    })?;
    let style = cli.style.as_deref().map(read_style).transpose()?;
    let input = read_input()?;
    let api = Api {
        base_url,
        api_key,
        timeout: Duration::from_secs(cli.timeout),
    };
    let prompt = Prompt {
        model: &cli.model,
        level: &cli.level,
        system_instruction: style.as_deref(),
        input: &input,
    };
    let generated = gemini_write::generate(&api, &prompt, |retry| {
        eprintln!("gemini-write: {retry}");
        std::thread::sleep(retry.delay)
    })
    .map_err(|err| err.to_string())?;
    if let Some(usage) = generated.usage {
        eprintln!("使用トークン数: {usage}");
    }
    print!("{}", generated.text);
    if !generated.text.ends_with('\n') {
        println!();
    }
    Ok(())
}

fn base_url(configured: Option<String>) -> String {
    configured
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
}

fn read_style(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|err| {
        format!(
            "文体ルールファイル {} を読み込めませんでした: {err}。",
            path.display()
        )
    })
}

fn read_input() -> Result<String, String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|err| format!("標準入力を読み込めませんでした: {err}。"))?;
    if input.trim().is_empty() {
        return Err("標準入力が空でした。標準入力から指示を渡してください。".to_string());
    }
    Ok(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ベース_url_が未設定か空なら既定の_url_を使う() {
        assert_eq!(base_url(None), "https://generativelanguage.googleapis.com");
        assert_eq!(
            base_url(Some(String::new())),
            "https://generativelanguage.googleapis.com"
        );
        assert_eq!(
            base_url(Some("http://127.0.0.1:8080".to_string())),
            "http://127.0.0.1:8080"
        );
    }
}
