use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default = "default_model")]
    pub default_model: String,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    #[serde(default = "default_search_context")]
    pub search_context: String,
    #[serde(default = "default_top_p")]
    pub top_p: f32,
}

fn default_model() -> String {
    "perplexity/sonar-pro".to_string()
}

fn default_temperature() -> f32 {
    0.7
}

fn default_max_tokens() -> u32 {
    4096
}

fn default_search_context() -> String {
    "medium".to_string()
}

fn default_top_p() -> f32 {
    1.0
}

impl Default for Config {
    fn default() -> Self {
        Self {
            api_key: None,
            default_model: default_model(),
            temperature: default_temperature(),
            max_tokens: default_max_tokens(),
            search_context: default_search_context(),
            top_p: default_top_p(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let mut config = Config::default();

        if let Some(path) = config_path() {
            if path.exists() {
                let content = std::fs::read_to_string(&path)?;
                let file_config: Config = toml::from_str(&content)?;
                config.merge(file_config);
            }
        }

        if let Ok(key) = std::env::var("OPENROUTER_API_KEY") {
            config.api_key = Some(key);
        }

        Ok(config)
    }

    pub fn merge(&mut self, other: Config) {
        if other.api_key.is_some() {
            self.api_key = other.api_key;
        }
        if other.default_model != default_model() {
            self.default_model = other.default_model;
        }
        if other.temperature != default_temperature() {
            self.temperature = other.temperature;
        }
        if other.max_tokens != default_max_tokens() {
            self.max_tokens = other.max_tokens;
        }
        if other.search_context != default_search_context() {
            self.search_context = other.search_context;
        }
        if other.top_p != default_top_p() {
            self.top_p = other.top_p;
        }
    }
}

fn config_path() -> Option<PathBuf> {
    if let Some(dir) = dirs::config_dir() {
        let path = dir.join("perplexitycli").join("config.toml");
        if path.exists() {
            return Some(path);
        }
    }
    if let Some(home) = dirs::home_dir() {
        let legacy = home
            .join(".config")
            .join("perplexitycli")
            .join("config.toml");
        if legacy.exists() {
            return Some(legacy);
        }
    }
    dirs::config_dir().map(|d| d.join("perplexitycli").join("config.toml"))
}
