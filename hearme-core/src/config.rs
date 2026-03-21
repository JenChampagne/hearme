use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

use crate::Result;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub transcribe: TranscribeConfig,
    pub recordings: RecordingsConfig,
    pub clipboard: ClipboardConfig,
    pub notifications: NotificationsConfig,
    pub correct: CorrectConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TranscribeConfig {
    pub engine: String,
    pub model: String,
    pub gpu: GpuMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GpuMode {
    #[default]
    Auto,
    Cpu,
    Cuda,
    Metal,
    Vulkan,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingsConfig {
    pub directory: Option<PathBuf>,
    pub keep: Option<RetentionPolicy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RetentionPolicy {
    Count(usize),
    Duration(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipboardConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationsConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CorrectConfig {
    pub api_url: Option<String>,
    pub model: Option<String>,
    pub default_context: String,
    pub contexts: HashMap<String, ContextConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextConfig {
    pub prompt: String,
}

// --- Defaults ---

// Default is derived; field-level defaults come from each
// subsection's own Default impl.

impl Default for TranscribeConfig {
    fn default() -> Self {
        Self {
            engine: "whisper".into(),
            model: "base.en".into(),
            gpu: GpuMode::default(),
        }
    }
}

impl Default for RecordingsConfig {
    fn default() -> Self {
        Self {
            directory: None,
            keep: Some(RetentionPolicy::Duration("7d".into())),
        }
    }
}

impl Default for ClipboardConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl Default for CorrectConfig {
    fn default() -> Self {
        let mut contexts = HashMap::new();
        contexts.insert(
            "general".into(),
            ContextConfig {
                prompt: "Fix transcription errors, punctuation, and capitalization. \
                         Output only the corrected text."
                    .into(),
            },
        );
        contexts.insert(
            "technical".into(),
            ContextConfig {
                prompt: "Fix transcription errors in technical/programming content. \
                         Preserve code terms, variable names, and technical jargon. \
                         Output only the corrected text."
                    .into(),
            },
        );
        Self {
            api_url: None,
            model: None,
            default_context: "general".into(),
            contexts,
        }
    }
}

// --- Loading ---

impl Config {
    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("hearme")
            .join("config.toml")
    }

    pub fn load() -> Result<Self> {
        let path = Self::config_path();
        if path.exists() {
            let contents = std::fs::read_to_string(&path)?;
            let config: Config = toml::from_str(&contents)?;
            Ok(config)
        } else {
            log::debug!("no config file at {}, using defaults", path.display());
            Ok(Config::default())
        }
    }

    pub fn recordings_dir(&self) -> PathBuf {
        self.recordings.directory.clone().unwrap_or_else(|| {
            dirs::cache_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("hearme")
                .join("recordings")
        })
    }

    pub fn models_dir() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("hearme")
            .join("models")
    }

    /// Resolve a context prompt by name. Falls back to default_context, then "general".
    pub fn resolve_context(&self, name: Option<&str>) -> &str {
        let key = name.unwrap_or(&self.correct.default_context);
        self.correct
            .contexts
            .get(key)
            .or_else(|| self.correct.contexts.get("general"))
            .map(|c| c.prompt.as_str())
            .unwrap_or("Fix transcription errors. Output only the corrected text.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_round_trips() {
        let config = Config::default();
        let toml_str = toml::to_string_pretty(&config).unwrap();
        let parsed: Config = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.transcribe.model, "base.en");
        assert!(parsed.clipboard.enabled);
    }

    #[test]
    fn empty_toml_uses_defaults() {
        let config: Config = toml::from_str("").unwrap();
        assert_eq!(config.transcribe.engine, "whisper");
        assert_eq!(config.transcribe.model, "base.en");
        assert!(config.notifications.enabled);
    }

    #[test]
    fn partial_toml_merges_with_defaults() {
        let config: Config = toml::from_str(
            r#"
            [transcribe]
            model = "small.en"
            "#,
        )
        .unwrap();
        assert_eq!(config.transcribe.model, "small.en");
        assert_eq!(config.transcribe.engine, "whisper");
        assert!(config.clipboard.enabled);
    }

    #[test]
    fn retention_policy_duration() {
        let config: Config = toml::from_str(
            r#"
            [recordings]
            keep = "30d"
            "#,
        )
        .unwrap();
        match config.recordings.keep {
            Some(RetentionPolicy::Duration(d)) => assert_eq!(d, "30d"),
            other => panic!("expected Duration, got {:?}", other),
        }
    }

    #[test]
    fn retention_policy_count() {
        let config: Config = toml::from_str(
            r#"
            [recordings]
            keep = 50
            "#,
        )
        .unwrap();
        match config.recordings.keep {
            Some(RetentionPolicy::Count(n)) => assert_eq!(n, 50),
            other => panic!("expected Count, got {:?}", other),
        }
    }

    #[test]
    fn context_resolution() {
        let config = Config::default();
        let prompt = config.resolve_context(Some("technical"));
        assert!(prompt.contains("technical"));

        let prompt = config.resolve_context(None);
        assert!(prompt.contains("Fix transcription"));

        let prompt = config.resolve_context(Some("nonexistent"));
        assert!(prompt.contains("Fix transcription"));
    }
}
