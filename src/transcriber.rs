//! Send WAV bytes to the whisper.cpp /inference endpoint and clean up the result.
//!
//! Mirrors the Python POC contract: multipart field `file` (audio/wav), response
//! JSON `{"text": "..."}`. Client-side strips whisper's bracketed non-speech
//! tokens (BLANK_AUDIO, NO_SPEECH, ...).

use std::time::Duration;

use anyhow::{Context, Result};
use regex::Regex;

pub fn transcribe(wav: &[u8], inference_url: &str) -> Result<String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()?;

    let part = reqwest::blocking::multipart::Part::bytes(wav.to_vec())
        .file_name("dictation.wav")
        .mime_str("audio/wav")?;
    let form = reqwest::blocking::multipart::Form::new()
        .text("language", "en")
        .part("file", part);

    let resp = client
        .post(inference_url)
        .multipart(form)
        .send()
        .context("whisper /inference request failed")?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().unwrap_or_default();
        anyhow::bail!(
            "whisper /inference HTTP {status}: {}",
            body.trim()
        );
    }

    let json: serde_json::Value = resp
        .json()
        .with_context(|| format!("whisper returned non-JSON (HTTP {status})"))?;
    let text = json
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let re = Regex::new(
        r"(?i)\[(?:BLANK_AUDIO|NO_SPEECH|MUSIC|SILENCE|NOISE|LAUGHTER|APPLAUSE)\]",
    )
    .unwrap();
    Ok(re.replace_all(&text, "").trim().to_string())
}
