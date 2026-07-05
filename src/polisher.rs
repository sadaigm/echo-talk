//! Optional AI cleanup: send the raw transcript to an OpenAI-compatible
//! `/v1/chat/completions` endpoint with the cleanup system prompt.
//!
//! The caller is responsible for the hard fallback: on ANY error here it
//! uses the raw transcript instead (per tauri_rust_design.md §4 Polish).

use std::time::Duration;

use anyhow::{anyhow, Result};
use serde::Serialize;

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMessage<'a>>,
    stream: bool,
    temperature: f32,
}

pub fn polish(
    raw: &str,
    llm_base_url: &str,
    model: &str,
    system_prompt: &str,
    api_key: &str,
) -> Result<String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()?;

    let url = format!(
        "{}/v1/chat/completions",
        llm_base_url.trim_end_matches('/')
    );
    let body = ChatRequest {
        model,
        messages: vec![
            ChatMessage {
                role: "system",
                content: system_prompt,
            },
            ChatMessage { role: "user", content: raw },
        ],
        stream: false,
        temperature: 0.0,
    };

    let mut req = client.post(&url).json(&body);
    if !api_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {api_key}"));
    }
    let resp = req.send()?;
    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().unwrap_or_default();
        anyhow::bail!("LLM HTTP {status}: {}", text.trim());
    }

    let json: serde_json::Value = resp.json()?;
    let content = json
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("LLM response missing choices[0].message.content"))?;
    Ok(content.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;

    /// Hits the real LLM at the configured endpoint. Run explicitly:
    ///   cargo test polish_real -- --ignored --nocapture
    #[test]
    #[ignore]
    fn polish_real() {
        let cfg = config::load().unwrap();
        // Small/fast model: this just verifies the round-trip + response parse.
        let model = "gemma3:270m".to_string();
        eprintln!("using model: {model}");
        let out = polish(
            "uh, hello world um this is a, like, test you know",
            &cfg.llm_base_url,
            &model,
            &cfg.polish.system_prompt,
            &cfg.llm_api_key,
        )
        .expect("polish call failed");
        eprintln!("polished = {out:?}");
        assert!(!out.trim().is_empty());
    }
}
