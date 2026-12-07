use serde_json::{Value, json};

pub fn generate(base_url: &str, input: &str) -> String {
    let response: Value = reqwest::blocking::Client::new()
        .post(format!("{base_url}/v1beta/interactions"))
        .json(&json!({ "input": input }))
        .send()
        .unwrap()
        .json()
        .unwrap();
    response["steps"].as_array().unwrap().last().unwrap()["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}
