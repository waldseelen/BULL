use thiserror::Error;

/// Typed errors produced by `bull-core`.
#[derive(Debug, Error)]
pub enum CoreError {
    /// Failed to parse `config.toml` syntax.
    #[error("config.toml line {line}: {message}")]
    ConfigParse {
        /// 1-based line number where parsing failed.
        line: usize,
        /// Human-readable parse error detail.
        message: String,
    },

    /// Config parsed as valid TOML but violated a schema invariant.
    #[error("invalid config ({field}): {message}")]
    ConfigValidation {
        /// Config field path that failed validation.
        field: String,
        /// Explanation of why the value was rejected.
        message: String,
    },

    /// Serialization or persistence error for runtime state.
    #[error("storage error: {message}")]
    Storage {
        /// Description of the failure.
        message: String,
        /// Underlying cause when available.
        #[source]
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },
}

impl CoreError {
    /// Stable machine-readable error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ConfigParse { .. } => "CORE_CONFIG_PARSE",
            Self::ConfigValidation { .. } => "CORE_CONFIG_VALIDATION",
            Self::Storage { .. } => "CORE_STORAGE",
        }
    }
}
