/// Maximum timeout accepted by Windows `shutdown.exe /t` (10 years in seconds).
const MAX_SHUTDOWN_SECS: u32 = 315_360_000;

/// Parsed Windows shutdown timer command triggered by `config.shutdown_prefix`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownIntent {
    /// Schedule a shutdown after `seconds` (`shutdown.exe /s /t <seconds>`).
    Schedule {
        /// Total delay in seconds.
        seconds: u32,
        /// True when the user specified minutes (default unit); false when `s` suffix was used.
        from_minutes: bool,
    },
    /// Abort a pending scheduled shutdown (`shutdown.exe /a`).
    Abort,
}

impl ShutdownIntent {
    /// Human-readable row title for the result list.
    #[must_use]
    pub fn title(self) -> String {
        match self {
            Self::Abort => "Cancel scheduled shutdown".to_owned(),
            Self::Schedule { seconds: 0, .. } => "Shutdown Windows now".to_owned(),
            Self::Schedule {
                seconds,
                from_minutes: true,
            } => {
                let mins = seconds / 60;
                format!("Shutdown Windows in {mins} min ({seconds} s)")
            }
            Self::Schedule {
                seconds,
                from_minutes: false,
            } => format!("Shutdown Windows in {seconds} s"),
        }
    }

    /// Secondary subtitle showing the exact `shutdown.exe` arguments.
    #[must_use]
    pub fn subtitle(self) -> String {
        match self {
            Self::Abort => "shutdown.exe /a".to_owned(),
            Self::Schedule { seconds, .. } => format!("shutdown.exe /s /t {seconds}"),
        }
    }
}

/// Parses `<prefix> <minutes|seconds+s|a>` (case-insensitive prefix).
///
/// Examples with default prefix `"/sd"`:
/// - `"/sd 80"` -> `Schedule { seconds: 4800, from_minutes: true }`
/// - `"/sd 2000s"` -> `Schedule { seconds: 2000, from_minutes: false }`
/// - `"/sd a"` -> `Abort`
#[must_use]
pub fn parse_shutdown(input: &str, prefix: &str) -> Option<ShutdownIntent> {
    let trimmed = input.trim();
    let pfx = prefix.trim();
    if trimmed.is_empty() || pfx.is_empty() {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    let pfx_lower = pfx.to_ascii_lowercase();
    let rest = lower.strip_prefix(&pfx_lower)?;

    // Require whitespace between prefix and argument so `/sd` alone doesn't accidentally fire.
    let arg = rest.strip_prefix(char::is_whitespace)?.trim();
    if arg.is_empty() {
        return None;
    }

    if matches!(arg, "a" | "abort" | "cancel" | "iptal") {
        return Some(ShutdownIntent::Abort);
    }

    if let Some(sec_str) = arg.strip_suffix('s') {
        let secs: u32 = sec_str.trim().parse().ok()?;
        if secs <= MAX_SHUTDOWN_SECS {
            return Some(ShutdownIntent::Schedule {
                seconds: secs,
                from_minutes: false,
            });
        }
        return None;
    }

    let mins: u32 = arg.parse().ok()?;
    let secs = mins.checked_mul(60)?;
    if secs <= MAX_SHUTDOWN_SECS {
        return Some(ShutdownIntent::Schedule {
            seconds: secs,
            from_minutes: true,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_shutdown_minutes_seconds_and_abort() {
        assert_eq!(
            parse_shutdown("/sd 80", "/sd"),
            Some(ShutdownIntent::Schedule {
                seconds: 4800,
                from_minutes: true,
            })
        );
        assert_eq!(
            parse_shutdown("/SD 2000s", "/sd"),
            Some(ShutdownIntent::Schedule {
                seconds: 2000,
                from_minutes: false,
            })
        );
        assert_eq!(parse_shutdown("/sd a", "/sd"), Some(ShutdownIntent::Abort));
        assert_eq!(
            parse_shutdown("/sd iptal", "/sd"),
            Some(ShutdownIntent::Abort)
        );
    }

    #[test]
    fn test_parse_shutdown_custom_prefix_and_invalid_inputs() {
        assert_eq!(
            parse_shutdown("shutdown 30", "shutdown"),
            Some(ShutdownIntent::Schedule {
                seconds: 1800,
                from_minutes: true,
            })
        );
        assert_eq!(parse_shutdown("/sd", "/sd"), None);
        assert_eq!(parse_shutdown("/sd abc", "/sd"), None);
        assert_eq!(parse_shutdown("/sd80", "/sd"), None);
        assert_eq!(parse_shutdown("/sd -10", "/sd"), None);
    }
}
