/// Returns the message worth showing to the user for one line of cloudflared output:
/// error/fatal JSON log entries, and any plain-text line (cloudflared prints some fatal
/// errors before its JSON logger is set up).
pub fn error_message(line: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Entry {
        level: String,
        #[serde(default)]
        message: String,
        error: Option<String>,
    }

    let line = line.trim();
    // Usage errors end with a hint like "See 'cloudflared tunnel run --help'.": keep the error before it.
    if line.is_empty() || line.starts_with("See '") {
        return None;
    }

    match serde_json::from_str::<Entry>(line) {
        Ok(entry) if entry.level == "error" || entry.level == "fatal" => Some(match entry.error {
            Some(error) => format!("{}: {}", entry.message, error),
            None => entry.message,
        }),
        Ok(_) => None,
        Err(_) => Some(line.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_error() {
        let line = r#"{"level":"error","message":"Unauthorized: Invalid tunnel secret","time":"t"}"#;
        assert_eq!(error_message(line).as_deref(), Some("Unauthorized: Invalid tunnel secret"));
    }

    #[test]
    fn json_error_with_error_field() {
        let line = r#"{"level":"error","error":"dial tcp: timeout","message":"Failed to connect"}"#;
        assert_eq!(error_message(line).as_deref(), Some("Failed to connect: dial tcp: timeout"));
    }

    #[test]
    fn json_info_is_ignored() {
        let line = r#"{"level":"info","message":"Registered tunnel connection"}"#;
        assert_eq!(error_message(line), None);
    }

    #[test]
    fn json_fatal() {
        assert_eq!(error_message(r#"{"level":"fatal","message":"boom"}"#).as_deref(), Some("boom"));
    }

    #[test]
    fn plain_text_line() {
        let line = "Provided Tunnel token is not valid.";
        assert_eq!(error_message(line).as_deref(), Some("Provided Tunnel token is not valid."));
    }

    #[test]
    fn help_hint_is_ignored() {
        assert_eq!(error_message("See 'cloudflared tunnel run --help'."), None);
    }

    #[test]
    fn blank_line_is_ignored() {
        assert_eq!(error_message("   "), None);
    }
}
