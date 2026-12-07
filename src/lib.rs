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
    pub system_instruction: Option<&'a str>,
    pub input: &'a str,
}

pub fn generate(api: &Api, prompt: &Prompt) -> String {
    let body = request_body(prompt);
    let response: Value = reqwest::blocking::Client::new()
        .post(format!("{}/{API_VERSION}/interactions", api.base_url))
        .header("x-goog-api-key", api.api_key)
        .header("Api-Revision", API_REVISION)
        .json(&body)
        .send()
        .unwrap()
        .json()
        .unwrap();
    extract_text(&response)
}

fn request_body(prompt: &Prompt) -> Value {
    let mut body = json!({
        "model": prompt.model,
        "input": prompt.input,
        "generation_config": { "thinking_level": prompt.level },
    });
    if let Some(system_instruction) = prompt.system_instruction {
        body["system_instruction"] = json!(system_instruction);
    }
    body
}

fn extract_text(response: &Value) -> String {
    let last_step = response["steps"].as_array().unwrap().last().unwrap();
    last_step["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|block| block["text"].as_str())
        .collect()
}
