use std::io::Read;

use clap::Parser;

#[derive(Parser)]
struct Cli {}

fn main() {
    Cli::parse();
    let base_url = std::env::var("GEMINI_WRITE_BASE_URL").unwrap();
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    println!("{}", gemini_write::generate(&base_url, &input));
}
