use std::time::Duration;

use crate::config::CorrectConfig;
use crate::Result;

pub struct Corrector {
    api_url: String,
    model: String,
}

impl Corrector {
    /// Try to detect a local LLM backend. Returns None if nothing is reachable.
    pub fn detect(config: &CorrectConfig) -> Option<Self> {
        if let Some(url) = &config.api_url {
            if probe(url) {
                return Some(Self {
                    api_url: url.clone(),
                    model: config.model.clone().unwrap_or_default(),
                });
            }
            log::warn!("configured api_url {} is not reachable", url);
            return None;
        }

        // Probe known local LLM ports
        let probes = [
            ("http://localhost:11434", "ollama"),
            ("http://localhost:1234", "lm-studio"),
        ];

        for (url, name) in probes {
            if probe(url) {
                log::info!("detected {} at {}", name, url);
                return Some(Self {
                    api_url: url.to_string(),
                    model: config.model.clone().unwrap_or_default(),
                });
            }
        }

        None
    }

    pub fn correct(&self, text: &str, context_prompt: &str) -> Result<String> {
        let body = serde_json::json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": context_prompt},
                {"role": "user", "content": text}
            ],
            "temperature": 0,
            "max_tokens": text.len() * 2 + 100
        });

        let resp = ureq::post(&format!("{}/v1/chat/completions", self.api_url))
            .timeout(Duration::from_secs(30))
            .send_json(&body)?;

        let result: serde_json::Value = resp.into_json()?;

        let corrected = result["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("unexpected response format from LLM")?;

        Ok(corrected.trim().to_string())
    }
}

fn probe(base_url: &str) -> bool {
    ureq::get(&format!("{}/v1/models", base_url))
        .timeout(Duration::from_millis(500))
        .call()
        .is_ok()
}
