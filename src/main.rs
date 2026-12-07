use std::io::Read;
use std::path::PathBuf;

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

fn main() {
    let cli = Cli::parse();
    let base_url = std::env::var(BASE_URL_ENV).unwrap();
    let api_key = std::env::var(API_KEY_ENV).unwrap_or_default();
    let style = cli
        .style
        .as_ref()
        .map(|path| std::fs::read_to_string(path).unwrap());
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    let api = Api {
        base_url: &base_url,
        api_key: &api_key,
    };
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
}
