//! Configuration: load ~/.echo-talk/config.json with env-var overrides.
//!
//! Mirrors the Python POC schema (config.example.json). Created from defaults
//! on first run, so `echotalk` works with zero setup — the user just edits
//! `jetson_ip` afterwards. Unknown keys (e.g. the POC's `_comment` notes) are
//! ignored, so an existing Python-era config.json loads unchanged.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub const DEFAULT_SYSTEM_PROMPT: &str = "You are a dictation cleanup assistant. The user message is a speech-to-text transcript that may contain recognition errors, filler words (um, uh), false starts, and missing punctuation. Fix transcription mistakes using context, remove fillers and false starts, add correct punctuation and capitalization, and preserve the speaker's meaning and tone. Output ONLY the cleaned-up text — no preamble, no quotation marks, no 'Here is...', no commentary.";

fn config_dir() -> Result<PathBuf> {
    let home = dirs::home_dir().context("could not determine home directory")?;
    Ok(home.join(".echo-talk"))
}

pub fn config_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("config.json"))
}

fn default_model() -> String {
    "qwen3:4b".into()
}
fn default_system_prompt() -> String {
    DEFAULT_SYSTEM_PROMPT.into()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PolishConfig {
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_system_prompt")]
    pub system_prompt: String,
}

/// On-disk shape (#[serde(default)] tolerates partial / old configs).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RawConfig {
    pub jetson_ip: String,
    pub inference_url: String,
    pub llm_base_url: String,
    pub llm_api_key: String,
    pub trigger_key: String,
    pub ai_enabled: bool,
    pub polish: PolishConfig,
    pub paste_settle_ms: u64,
    pub paste_restore_ms: u64,
}

/// Resolved config after env overrides + URL derivation.
#[derive(Debug, Clone)]
pub struct Config {
    pub inference_url: String,
    pub llm_base_url: String,
    pub llm_api_key: String,
    pub trigger_key: String,
    pub ai_enabled: bool,
    pub polish: PolishConfig,
    pub paste_settle_ms: u64,
    pub paste_restore_ms: u64,
}

fn env_or(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|s| !s.trim().is_empty())
}

fn platform_default_trigger() -> String {
    if cfg!(target_os = "macos") {
        "cmd_r".into()
    } else {
        "ctrl_r".into()
    }
}

pub fn load() -> Result<Config> {
    let dir = config_dir()?;
    fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;

    let path = config_path()?;
    let raw = if path.exists() {
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str::<RawConfig>(&text)
            .with_context(|| format!("parsing {} as JSON", path.display()))?
    } else {
        // First run: persist defaults so the user has something concrete to edit.
        let fresh = RawConfig::default();
        let _ = fs::write(&path, serde_json::to_string_pretty(&fresh).unwrap());
        fresh
    };

    let jetson_ip = env_or("ECHOTALK_JETSON_IP").unwrap_or(raw.jetson_ip);

    let inference_url = env_or("WHISPER_SERVER_URL")
        .or_else(|| {
            let s = raw.inference_url.trim();
            (!s.is_empty()).then(|| s.to_string())
        })
        .unwrap_or_else(|| format!("http://{}:8001/inference", jetson_ip));

    let llm_base_url = env_or("ECHOTALK_LLM_BASE_URL")
        .or_else(|| {
            let s = raw.llm_base_url.trim();
            (!s.is_empty()).then(|| s.to_string())
        })
        .unwrap_or_else(|| format!("http://{}:11434", jetson_ip));

    let llm_api_key = env_or("ECHOTALK_LLM_API_KEY")
        .or_else(|| {
            let s = raw.llm_api_key.trim();
            (!s.is_empty()).then(|| s.to_string())
        })
        .or_else(|| env_or("OPENAI_API_KEY"))
        .unwrap_or_default();

    let trigger_key = {
        let s = raw.trigger_key.trim();
        if s.is_empty() {
            platform_default_trigger()
        } else {
            s.to_string()
        }
    };

    let mut ai_enabled = raw.ai_enabled;
    if let Some(v) = std::env::var("ECHOTALK_AI_ENABLED").ok() {
        ai_enabled = matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        );
    }

    Ok(Config {
        inference_url,
        llm_base_url,
        llm_api_key,
        trigger_key,
        ai_enabled,
        polish: raw.polish,
        paste_settle_ms: raw.paste_settle_ms,
        paste_restore_ms: raw.paste_restore_ms,
    })
}
