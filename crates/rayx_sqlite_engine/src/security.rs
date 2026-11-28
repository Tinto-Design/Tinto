//! Path and name sanitization utilities modeled after Akavache's `SecurityUtilities`.
//!
//! Guards database names, cache names, and relative paths against traversal sequences (`..`, `/`,
//! `\`), invalid filename characters, Windows trailing dot/space stripping, and Windows reserved
//! device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`).

use std::path::{Component, Path, PathBuf};

/// Why a database/cache name or combined path was rejected.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SecurityError {
    /// The supplied name or path was empty or whitespace-only.
    #[error("{label} cannot be empty or whitespace")]
    Empty { label: &'static str },
    /// The name starts or ends with `.` or whitespace (Windows silently strips trailing dots/spaces).
    #[error("{label} '{value}' cannot start or end with '.' or whitespace")]
    InvalidEdgeCharacter { label: &'static str, value: String },
    /// The name contains path traversal tokens (`..`, `/`, `\`).
    #[error("{label} '{value}' contains path traversal characters ('..', '/', or '\\\\')")]
    PathTraversal { label: &'static str, value: String },
    /// The name contains characters disallowed in portable filenames.
    #[error("{label} '{value}' contains invalid filename character '{ch:?}'")]
    InvalidCharacter {
        label: &'static str,
        value: String,
        ch: char,
    },
    /// The name matches a Windows reserved device name.
    #[error("{label} '{value}' is a reserved system name")]
    ReservedName { label: &'static str, value: String },
    /// Combining a relative path with a base directory would escape the base directory.
    #[error("path '{relative}' escapes base directory '{base}'")]
    PathEscape { base: String, relative: String },
}

/// Windows reserved device names (case-insensitive).
const RESERVED_SYSTEM_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Returns `true` when `name` (or its stem before the first `.`) matches a Windows reserved
/// device name (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`), case-insensitively.
pub fn is_reserved_system_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    let upper = stem.to_ascii_uppercase();
    RESERVED_SYSTEM_NAMES.contains(&upper.as_str())
}

/// Validates a single portable filename component (e.g., cache name or store identifier).
pub fn validate_name(name: &str) -> Result<String, SecurityError> {
    validate_component(name, "Name")
}

/// Validates a database name so it is safe to use as a filename on every platform.
pub fn validate_database_name(name: &str) -> Result<String, SecurityError> {
    validate_component(name, "Database name")
}

fn validate_component(value: &str, label: &'static str) -> Result<String, SecurityError> {
    if value.trim().is_empty() {
        return Err(SecurityError::Empty { label });
    }
    if value.contains("..") || value.contains('/') || value.contains('\\') {
        return Err(SecurityError::PathTraversal {
            label,
            value: value.to_owned(),
        });
    }
    let starts_bad = value.starts_with('.') || value.starts_with(char::is_whitespace);
    let ends_bad = value.ends_with('.') || value.ends_with(char::is_whitespace);
    if starts_bad || ends_bad {
        return Err(SecurityError::InvalidEdgeCharacter {
            label,
            value: value.to_owned(),
        });
    }
    for ch in value.chars() {
        if is_invalid_filename_char(ch) {
            return Err(SecurityError::InvalidCharacter {
                label,
                value: value.to_owned(),
                ch,
            });
        }
    }
    if is_reserved_system_name(value) {
        return Err(SecurityError::ReservedName {
            label,
            value: value.to_owned(),
        });
    }
    Ok(value.to_owned())
}

fn is_invalid_filename_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

/// Combines `base` and `relative`, normalizing lexically and rejecting any relative path that
/// would escape `base` (via `..`, root/prefix components, or invalid characters).
pub fn safe_path_combine(base: &Path, relative: &str) -> Result<PathBuf, SecurityError> {
    if base.as_os_str().is_empty() {
        return Err(SecurityError::Empty { label: "Base path" });
    }
    if relative.trim().is_empty() {
        return Err(SecurityError::Empty {
            label: "Relative path",
        });
    }
    if relative.contains('\0') {
        return Err(SecurityError::InvalidCharacter {
            label: "Relative path",
            value: relative.to_owned(),
            ch: '\0',
        });
    }

    let mut depth: usize = 0;
    let mut cleaned = PathBuf::new();
    for segment in relative.split(['/', '\\']) {
        if segment.is_empty() {
            // Leading slash/backslash is an absolute/rooted path, which escapes `base`.
            if cleaned.as_os_str().is_empty() {
                return Err(SecurityError::PathEscape {
                    base: base.display().to_string(),
                    relative: relative.to_owned(),
                });
            }
            continue;
        }
        if segment == "." {
            continue;
        }
        if segment == ".." {
            if depth == 0 {
                return Err(SecurityError::PathEscape {
                    base: base.display().to_string(),
                    relative: relative.to_owned(),
                });
            }
            depth -= 1;
            cleaned.pop();
            continue;
        }
        let validated = validate_component(segment, "Path segment")?;
        depth += 1;
        cleaned.push(validated);
    }

    if cleaned.as_os_str().is_empty() {
        return Err(SecurityError::Empty {
            label: "Relative path",
        });
    }

    // Reject Windows drive-letter prefixes or rooted paths even if parsed as a single segment.
    for component in cleaned.components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(SecurityError::PathEscape {
                base: base.display().to_string(),
                relative: relative.to_owned(),
            });
        }
    }

    Ok(base.join(cleaned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_names() {
        assert_eq!(validate_database_name("default").unwrap(), "default");
        assert_eq!(
            validate_database_name("studio-user_v2.sqlite").unwrap(),
            "studio-user_v2.sqlite"
        );
        assert_eq!(validate_name("my app db").unwrap(), "my app db");
    }

    #[test]
    fn rejects_empty_and_edge_characters() {
        assert!(matches!(
            validate_database_name(""),
            Err(SecurityError::Empty { .. })
        ));
        assert!(matches!(
            validate_database_name("   "),
            Err(SecurityError::Empty { .. })
        ));
        for bad in [".hidden", "trailing.", " leading", "trailing ", ".both."] {
            assert!(
                matches!(
                    validate_database_name(bad),
                    Err(SecurityError::InvalidEdgeCharacter { .. })
                ),
                "expected InvalidEdgeCharacter for {bad:?}"
            );
        }
    }

    #[test]
    fn rejects_traversal_and_invalid_chars() {
        for bad in ["../escape", "a/b", "a\\b", "a..b"] {
            assert!(
                matches!(
                    validate_database_name(bad),
                    Err(SecurityError::PathTraversal { .. })
                ),
                "expected PathTraversal for {bad:?}"
            );
        }
        for bad in ["a:b", "a*b", "a?b", "a<b", "a>b", "a|b", "a\"b", "a\0b"] {
            assert!(
                matches!(
                    validate_database_name(bad),
                    Err(SecurityError::InvalidCharacter { .. })
                ),
                "expected InvalidCharacter for {bad:?}"
            );
        }
    }

    #[test]
    fn rejects_windows_reserved_device_names() {
        for bad in [
            "CON",
            "con",
            "Prn",
            "AUX",
            "nul",
            "COM1",
            "com9",
            "LPT1",
            "lpt9",
            "CON.sqlite",
            "nul.db",
        ] {
            assert!(
                matches!(
                    validate_database_name(bad),
                    Err(SecurityError::ReservedName { .. })
                ),
                "expected ReservedName for {bad:?}"
            );
        }
        assert!(validate_database_name("console").is_ok());
        assert!(validate_database_name("com10").is_ok());
    }

    #[test]
    fn safe_path_combine_blocks_escapes_and_allows_nested_paths() {
        let base = Path::new("/data/app");
        assert_eq!(
            safe_path_combine(base, "sub/db.sqlite").unwrap(),
            PathBuf::from("/data/app/sub/db.sqlite")
        );
        assert_eq!(
            safe_path_combine(base, "a/b/../db.sqlite").unwrap(),
            PathBuf::from("/data/app/a/db.sqlite")
        );
        for escape in [
            "../outside.sqlite",
            "a/../../outside.sqlite",
            "/etc/passwd",
            "\\windows\\system32",
            "sub/CON.sqlite",
            "sub/bad.",
        ] {
            assert!(
                safe_path_combine(base, escape).is_err(),
                "expected error for {escape:?}"
            );
        }
    }
}
