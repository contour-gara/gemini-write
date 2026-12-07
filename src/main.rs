use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use gemini_write::{Api, DEFAULT_LEVEL, DEFAULT_MODEL, Prompt};

const API_KEY_ENV: &str = "GEMINI_WRITE_GEMINI_API_KEY";
const BASE_URL_ENV: &str = "GEMINI_WRITE_BASE_URL";

#[derive(Parser)]
struct Cli {
    #[arg(long, default_value = DEFAULT_MODEL)]
    model: String,

    #[arg(long, default_value = DEFAULT_LEVEL)]
    level: String,

    #[arg(long)]
    style: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let base_url = std::env::var(BASE_URL_ENV).unwrap();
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
    let style = cli
        .style
        .as_ref()
        .map(|path| std::fs::read_to_string(path).unwrap());
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|err| format!("標準入力を読み込めませんでした: {err}。"))?;
    if input.trim().is_empty() {
        return Err("標準入力が空でした。標準入力から指示を渡してください。".to_string());
    }
    let api = Api { base_url, api_key };
    let prompt = Prompt {
        model: &cli.model,
        level: &cli.level,
        system_instruction: style.as_deref(),
        input: &input,
    };
    let generated = gemini_write::generate(&api, &prompt);
    if let Some(usage) = generated.usage {
        eprintln!("使用トークン数: {usage}");
    }
    println!("{}", generated.text);
    Ok(())
}
