use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum JsonToolError {
    #[error("invalid JSON: {0}")]
    Invalid(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonReport {
    pub valid: bool,
    pub formatted: Option<String>,
    pub error: Option<String>,
}

pub fn validate_json(input: &str) -> JsonReport {
    match format_json(input) {
        Ok(formatted) => JsonReport {
            valid: true,
            formatted: Some(formatted),
            error: None,
        },
        Err(error) => JsonReport {
            valid: false,
            formatted: None,
            error: Some(error.to_string()),
        },
    }
}

pub fn format_json(input: &str) -> Result<String, JsonToolError> {
    let value: serde_json::Value = serde_json::from_str(input)?;
    Ok(serde_json::to_string_pretty(&value)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_valid_json() {
        let formatted = format_json(r#"{"b":2,"a":[true]}"#).unwrap();
        assert!(formatted.contains("\"a\""));
        assert!(validate_json(&formatted).valid);
    }

    #[test]
    fn reports_invalid_json() {
        let report = validate_json("{broken");
        assert!(!report.valid);
        assert!(report.error.unwrap().contains("invalid JSON"));
    }
}
