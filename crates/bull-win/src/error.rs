use thiserror::Error;

/// Typed errors produced by `bull-win`.
#[derive(Debug, Error)]
pub enum WinError {
    /// Win32 or COM API call failed with an HRESULT or OS error.
    #[error("{operation} failed: {message}")]
    Api {
        /// Name of the Win32/COM operation.
        operation: &'static str,
        /// Human-readable description.
        message: String,
        /// Underlying `windows::core::Error` when available.
        #[source]
        source: Option<windows::core::Error>,
    },

    /// Target item or path could not be launched or revealed.
    #[error("launch failed for {target}: {message}")]
    Launch {
        /// Target path, URL, or AUMID.
        target: String,
        /// Reason the launch failed.
        message: String,
    },

    /// Single-instance mutex or named-event coordination failed.
    #[error("single-instance error: {message}")]
    Instance {
        /// Detail of the mutex/event failure.
        message: String,
    },
}

impl WinError {
    /// Stable machine-readable error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Api { .. } => "WIN_API",
            Self::Launch { .. } => "WIN_LAUNCH",
            Self::Instance { .. } => "WIN_INSTANCE",
        }
    }

    /// Convenience constructor wrapping a `windows::core::Error`.
    #[must_use]
    pub fn from_windows(operation: &'static str, err: windows::core::Error) -> Self {
        let message = err.message();
        Self::Api {
            operation,
            message,
            source: Some(err),
        }
    }
}
