use std::io::Read;

use clap::Parser;
use gemini_write::{Api, DEFAULT_LEVEL, DEFAULT_MODEL, Prompt};

const API_KEY_ENV: &str = "GEMINI_WRITE_GEMINI_API_KEY";
const BASE_URL_ENV: &str = "GEMINI_WRITE_BASE_URL";

#[derive(Parser)]
struct Cli {}

fn main() {
    Cli::parse();
    let base_url = std::env::var(BASE_URL_ENV).unwrap();
    let api_key = std::env::var(API_KEY_ENV).unwrap_or_default();
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    let api = Api {
        base_url: &base_url,
        api_key: &api_key,
    };
    let prompt = Prompt {
        model: DEFAULT_MODEL,
        level: DEFAULT_LEVEL,
        input: &input,
    };
    println!("{}", gemini_write::generate(&api, &prompt));
}
