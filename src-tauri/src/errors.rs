//! Error classification shared by commands and the `player://error` event.

use serde::Serialize;

/// Matches `ErrorKind` in ui/src/lib/ipc.ts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    BotCheck,
    Network,
    Other,
}

/// A failure both emitted as `player://error` and used as a command rejection
/// (`{ kind, message }`, matching `IpcError` in ipc.ts).
#[derive(Clone, Debug, Serialize)]
pub struct IpcError {
    pub kind: ErrorKind,
    pub message: String,
}

impl IpcError {
    pub fn new(message: impl Into<String>) -> Self {
        let message = message.into();
        let kind = classify(&message);
        Self { kind, message }
    }

    pub fn with_kind(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for IpcError {}

impl From<anyhow::Error> for IpcError {
    fn from(error: anyhow::Error) -> Self {
        IpcError::new(format!("{error:#}"))
    }
}

/// Guesses the error kind from free text. Mirrors `classifyError` in ipc.ts.
pub fn classify(message: &str) -> ErrorKind {
    let lower = message.to_lowercase();
    if lower.contains("sign in to confirm")
        || lower.contains("not a bot")
        || lower.contains("bot check")
        || lower.contains("confirm you're not a bot")
        || lower.contains("confirm you\u{2019}re not a bot")
    {
        return ErrorKind::BotCheck;
    }
    if lower.contains("network")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("connection")
        || lower.contains("dns")
        || lower.contains("offline")
        || lower.contains("unreachable")
    {
        return ErrorKind::Network;
    }
    ErrorKind::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_bot_check() {
        assert_eq!(
            classify("ERROR: [youtube] Sign in to confirm you're not a bot."),
            ErrorKind::BotCheck
        );
        assert_eq!(classify("please prove you are not a bot"), ErrorKind::BotCheck);
    }

    #[test]
    fn detects_network() {
        assert_eq!(classify("connection timed out"), ErrorKind::Network);
        assert_eq!(classify("DNS lookup failed"), ErrorKind::Network);
        assert_eq!(classify("the host is unreachable"), ErrorKind::Network);
    }

    #[test]
    fn falls_back_to_other() {
        assert_eq!(classify("symphonia could not decode"), ErrorKind::Other);
        assert_eq!(classify(""), ErrorKind::Other);
    }

    #[test]
    fn bot_check_wins_over_network_wording() {
        // A bot-check message that also mentions a connection should still classify as bot_check.
        assert_eq!(
            classify("Sign in to confirm you're not a bot (connection closed)"),
            ErrorKind::BotCheck
        );
    }

    #[test]
    fn ipc_error_sets_kind_from_message() {
        let e = IpcError::new("connection timed out");
        assert_eq!(e.kind, ErrorKind::Network);
    }
}
