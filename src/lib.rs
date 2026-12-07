use serde_json::{Value, json};

pub const API_VERSION: &str = "v1beta";
pub const API_REVISION: &str = "2026-05-20";
pub const DEFAULT_MODEL: &str = "gemini-4-neon";
pub const DEFAULT_LEVEL: &str = "low";

pub struct Api<'a> {
    pub base_url: &'a str,
    pub api_key: &'a str,
}

pub struct Prompt<'a> {
    pub model: &'a str,
    pub level: &'a str,
    pub input: &'a str,
}

pub fn generate(api: &Api, prompt: &Prompt) -> String {
    let body = json!({
        "model": prompt.model,
        "input": prompt.input,
        "generation_config": { "thinking_level": prompt.level },
    });
    let response: Value = reqwest::blocking::Client::new()
        .post(format!("{}/{API_VERSION}/interactions", api.base_url))
        .header("x-goog-api-key", api.api_key)
        .header("Api-Revision", API_REVISION)
        .json(&body)
        .send()
        .unwrap()
        .json()
        .unwrap();
    response["steps"].as_array().unwrap().last().unwrap()["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}
