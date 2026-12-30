use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand};

use gemini_write::{
    Api, DEFAULT_BASE_URL, DEFAULT_LEVEL, DEFAULT_MODEL, DEFAULT_STYLE, DEFAULT_TIMEOUT_SECS,
    GUIDE, Prompt,
};

const API_KEY_ENV: &str = "GEMINI_WRITE_GEMINI_API_KEY";
const BASE_URL_ENV: &str = "GEMINI_WRITE_BASE_URL";

#[derive(Parser)]
#[command(
    version,
    args_conflicts_with_subcommands = true,
    about = "標準入力から受け取った指示で Gemini API に文章を生成させ、本文だけを標準出力へ出す"
)]
struct Cli {
    #[arg(long, default_value = DEFAULT_MODEL, help = "使うモデルの名前")]
    model: String,

    #[arg(
        long,
        default_value = DEFAULT_LEVEL,
        help = "思考レベルで、モデルごとに指定できる値が異なり、値は検証せずそのまま API へ渡す"
    )]
    level: String,

    #[arg(
        long,
        value_name = "FILE",
        help = "システム指示として送る文体ルールファイルのパスで、省略時は内蔵の文体ルールを送る"
    )]
    style: Option<PathBuf>,

    #[arg(
        long,
        conflicts_with = "style",
        help = "--style と同時に指定できず、文体ルールを送らずに生成する"
    )]
    no_style: bool,

    #[arg(
        long,
        value_name = "FILE",
        help = "本文に残っているかを確かめる語句を 1 行に 1 つずつ書いたファイルのパスで、欠けていれば終了コード 1 で終了する"
    )]
    require: Option<PathBuf>,

    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = DEFAULT_TIMEOUT_SECS,
        help = "1 回のリクエストのタイムアウト秒数で、Retry-After で待つ秒数の上限も兼ねる"
    )]
    timeout: u64,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(
        about = "AI エージェント向けの使い方を表示するサブコマンドで、依頼文の書き方から出力の確かめ方までを説明する"
    )]
    Guide,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Some(Command::Guide) = cli.command {
        print!("{GUIDE}");
        return ExitCode::SUCCESS;
    }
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
        format!("環境変数 {API_KEY_ENV} が未設定か空です。Gemini API のキーを設定してください。")
    })?;
    let style = cli.style.as_deref().map(read_style).transpose()?;
    let required = cli
        .require
        .as_deref()
        .map(read_required)
        .transpose()?
        .unwrap_or_default();
    let input = read_input()?;
    let api = Api {
        base_url,
        api_key,
        timeout: Duration::from_secs(cli.timeout),
    };
    let prompt = Prompt {
        model: &cli.model,
        level: &cli.level,
        system_instruction: (!cli.no_style).then(|| style.as_deref().unwrap_or(DEFAULT_STYLE)),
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
    let missing: Vec<String> = required
        .into_iter()
        .filter(|phrase| !generated.text.contains(phrase))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "--require のファイルに書いた語句のうち、次の語句が本文にありませんでした。本文は標準出力に出してあります。\n{}",
            missing.join("\n")
        ));
    }
    Ok(())
}

fn base_url(configured: Option<String>) -> String {
    configured
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
}

fn read_style(path: &Path) -> Result<String, String> {
    read_file("文体ルールのファイル", path)
}

fn read_required(path: &Path) -> Result<Vec<String>, String> {
    let content = read_file("--require のファイル", path)?;
    let phrases: Vec<String> = content
        .strip_prefix('\u{feff}')
        .unwrap_or(&content)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect();
    if phrases.is_empty() {
        return Err(format!(
            "--require のファイル {path} に語句がありません。1 行に 1 つずつ語句を書いてください。",
            path = path.display()
        ));
    }
    Ok(phrases)
}

fn read_file(label: &str, path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|err| {
        format!(
            "{label} {path} を読めませんでした: {err}。",
            path = path.display()
        )
    })
}

fn read_input() -> Result<String, String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|err| format!("標準入力を読めませんでした: {err}。"))?;
    if input.trim().is_empty() {
        return Err("標準入力が空か空白だけです。標準入力から指示を渡してください。".to_string());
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
