//! Version numbers: up to four whole numbers separated by dots (`4.2.0`, `3.10.1`, `57`). Anything after `-` or `+`
//! is ignored, and a leading `v` is allowed. Two versions compare number by number, so 4.10.0 is newer than 4.9.9.

use std::cmp::Ordering;

/// The numbers in a version, or None when it isn't one.
pub fn parse(v: &str) -> Option<[u64; 4]> {
    let core = v.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    if core.is_empty() {
        return None;
    }
    let mut out = [0u64; 4];
    for (i, part) in core.split('.').enumerate() {
        if i >= 4 || part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out[i] = part.parse().ok()?;
    }
    Some(out)
}

/// Compares two versions. Ones that can't be read sort before every real version.
pub fn compare(a: &str, b: &str) -> Ordering {
    parse(a).cmp(&parse(b))
}

/// Is `a` newer than `b`? False when either can't be read.
pub fn newer(a: &str, b: &str) -> bool {
    matches!((parse(a), parse(b)), (Some(x), Some(y)) if x > y)
}

/// Is this safe to use as a folder name under `versions/`?
pub fn folder_safe(v: &str) -> bool {
    !v.is_empty() && v.len() <= 64 && v.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+' | b'_')) && !v.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_compare_as_numbers() {
        assert!(newer("4.10.0", "4.9.9"));
        assert!(newer("v5", "4.99.99"));
        assert!(newer("58", "57"));
        assert!(newer("1.0.0.1", "1.0.0"));
        assert!(!newer("4.2.0", "4.2.0"));
        assert!(!newer("4.2.0-beta", "4.2.0"));
        assert!(!newer("bad", "1.0.0") && !newer("1.0.0", "bad"));
        assert_eq!(compare("1.2", "1.2.0"), Ordering::Equal);
    }
    #[test]
    fn junk_is_not_a_version() {
        for v in ["", "v", "1..2", "1.2.3.4.5", "1.x", " ", "-1"] {
            assert!(parse(v).is_none(), "{v:?}");
        }
    }
    #[test]
    fn folder_names() {
        assert!(folder_safe("4.2.0") && folder_safe("4.2.0-beta.1"));
        assert!(!folder_safe("../4") && !folder_safe("4/2") && !folder_safe("") && !folder_safe(".."));
    }
}
