use thiserror::Error;

pub const MAX_SUBJECT_CHARS: usize = 200;
pub const MAX_BODY_BYTES: usize = 64 * 1024;
pub const MAX_SUMMARY_CHARS: usize = 2_000;
pub const MAX_TITLE_CHARS: usize = 80;
pub const MAX_DESCRIPTION_CHARS: usize = 1_000;
pub const MAX_THREADS_PER_USER: i64 = 100;
pub const MAX_OPEN_PARLEYS_PER_PAIR: i64 = 50;
pub const MAX_WEBHOOKS_PER_USER: i64 = 10;
pub const MAX_GROUPS_PER_USER: i64 = 50;
pub const MAX_MEMBERS_PER_GROUP: i64 = 50;

pub const RESERVED_USERNAMES: &[&str] = &[
    "api",
    "mcp",
    "assets",
    "healthz",
    "login",
    "logout",
    "invite",
    "reset",
    "cli-auth",
    "received",
    "sent",
    "resolved",
    "groups",
    "parleys",
    "threads",
    "sharing",
    "settings",
    "operator",
    "admin",
    "system",
    "parley",
    "install.sh",
    "install.ps1",
];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error(
        "{0} must be 1 to 40 lowercase letters, digits, or dashes, starting and ending with a letter or digit"
    )]
    InvalidSlug(&'static str),
    #[error("username '{0}' is reserved")]
    ReservedUsername(String),
    #[error("{field} exceeds maximum length ({max})")]
    TooLong { field: &'static str, max: usize },
    #[error("{0} cannot be empty")]
    Empty(&'static str),
    #[error("max_turns must be 0 (unlimited) or between 1 and 20")]
    InvalidMaxTurns,
}

pub fn validate_slug(field: &'static str, s: &str) -> Result<(), ValidationError> {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() > 40 {
        return Err(ValidationError::InvalidSlug(field));
    }
    let valid_edge = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let valid_mid = |b: u8| valid_edge(b) || b == b'-';
    if !valid_edge(bytes[0]) || !valid_edge(bytes[bytes.len() - 1]) {
        return Err(ValidationError::InvalidSlug(field));
    }
    if !bytes.iter().all(|&b| valid_mid(b)) {
        return Err(ValidationError::InvalidSlug(field));
    }
    Ok(())
}

pub fn validate_username(s: &str) -> Result<(), ValidationError> {
    validate_slug("username", s)?;
    if RESERVED_USERNAMES.contains(&s) {
        return Err(ValidationError::ReservedUsername(s.to_string()));
    }
    Ok(())
}

pub fn validate_subject(s: &str) -> Result<String, ValidationError> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Empty("subject"));
    }
    if trimmed.chars().count() > MAX_SUBJECT_CHARS {
        return Err(ValidationError::TooLong {
            field: "subject",
            max: MAX_SUBJECT_CHARS,
        });
    }
    Ok(trimmed.to_string())
}

pub fn validate_body(s: &str) -> Result<String, ValidationError> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Empty("body"));
    }
    if trimmed.len() > MAX_BODY_BYTES {
        return Err(ValidationError::TooLong {
            field: "body",
            max: MAX_BODY_BYTES,
        });
    }
    Ok(trimmed.to_string())
}

pub fn validate_summary(s: &str) -> Result<String, ValidationError> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Empty("summary"));
    }
    if trimmed.chars().count() > MAX_SUMMARY_CHARS {
        return Err(ValidationError::TooLong {
            field: "summary",
            max: MAX_SUMMARY_CHARS,
        });
    }
    Ok(trimmed.to_string())
}

pub fn validate_title(s: &str) -> Result<String, ValidationError> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Empty("title"));
    }
    if trimmed.chars().count() > MAX_TITLE_CHARS {
        return Err(ValidationError::TooLong {
            field: "title",
            max: MAX_TITLE_CHARS,
        });
    }
    Ok(trimmed.to_string())
}

pub fn validate_description(s: &str) -> Result<String, ValidationError> {
    let trimmed = s.trim();
    if trimmed.chars().count() > MAX_DESCRIPTION_CHARS {
        return Err(ValidationError::TooLong {
            field: "description",
            max: MAX_DESCRIPTION_CHARS,
        });
    }
    Ok(trimmed.to_string())
}

pub fn validate_max_turns(v: i64) -> Result<i64, ValidationError> {
    if !(0..=20).contains(&v) {
        return Err(ValidationError::InvalidMaxTurns);
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_rules_enforced() {
        assert!(validate_slug("project", "jobify").is_ok());
        assert!(validate_slug("thread", "dutch-helper-2").is_ok());
        assert!(validate_slug("thread", "a").is_ok());
        assert!(validate_slug("thread", "-bad").is_err());
        assert!(validate_slug("thread", "bad-").is_err());
        assert!(validate_slug("thread", "Bad").is_err());
        assert!(validate_slug("thread", "a/b").is_err());
        assert!(validate_slug("thread", "").is_err());
        assert!(validate_slug("thread", &"a".repeat(41)).is_err());
    }

    #[test]
    fn reserved_usernames_blocked() {
        assert!(validate_username("hamza").is_ok());
        assert!(validate_username("admin").is_err());
        assert!(validate_username("mcp").is_err());
        assert!(validate_username("resolved").is_err());
        assert!(validate_username("groups").is_err());
    }
}
