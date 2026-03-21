use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::config::RetentionPolicy;
use crate::Result;

/// Evict old recordings according to the retention policy.
/// Returns the number of files deleted.
pub fn evict(dir: &Path, policy: &Option<RetentionPolicy>) -> Result<usize> {
    let policy = match policy {
        Some(p) => p,
        None => return Ok(0),
    };

    if !dir.exists() {
        return Ok(0);
    }

    let mut entries: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "wav"))
        .collect();

    match policy {
        RetentionPolicy::Duration(dur_str) => {
            let max_age = parse_duration(dur_str)?;
            let now = SystemTime::now();
            let mut deleted = 0;

            for entry in &entries {
                if let Ok(meta) = entry.metadata() {
                    if let Ok(modified) = meta.modified() {
                        if let Ok(age) = now.duration_since(modified) {
                            if age > max_age && std::fs::remove_file(entry.path()).is_ok() {
                                log::debug!("evicted {}", entry.path().display());
                                deleted += 1;
                            }
                        }
                    }
                }
            }

            Ok(deleted)
        }
        RetentionPolicy::Count(max_count) => {
            if entries.len() <= *max_count {
                return Ok(0);
            }

            // Sort by modification time, newest first
            entries.sort_by(|a, b| {
                let ta = a
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                let tb = b
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                tb.cmp(&ta)
            });

            let mut deleted = 0;
            for entry in entries.iter().skip(*max_count) {
                if std::fs::remove_file(entry.path()).is_ok() {
                    log::debug!("evicted {}", entry.path().display());
                    deleted += 1;
                }
            }

            Ok(deleted)
        }
    }
}

fn parse_duration(s: &str) -> Result<Duration> {
    let s = s.trim();
    if s.is_empty() {
        return Err("empty duration string".into());
    }

    let (num_str, unit) = if let Some(n) = s.strip_suffix('d') {
        (n, 86400u64)
    } else if let Some(n) = s.strip_suffix('h') {
        (n, 3600u64)
    } else if let Some(n) = s.strip_suffix('m') {
        (n, 60u64)
    } else {
        return Err(format!("unknown duration unit in '{s}', use d/h/m").into());
    };

    let n: u64 = num_str
        .parse()
        .map_err(|_| format!("invalid number in duration: '{num_str}'"))?;

    Ok(Duration::from_secs(n * unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_durations() {
        assert_eq!(
            parse_duration("7d").unwrap(),
            Duration::from_secs(7 * 86400)
        );
        assert_eq!(
            parse_duration("24h").unwrap(),
            Duration::from_secs(24 * 3600)
        );
        assert_eq!(parse_duration("30m").unwrap(), Duration::from_secs(30 * 60));
    }

    #[test]
    fn parse_duration_errors() {
        assert!(parse_duration("").is_err());
        assert!(parse_duration("7x").is_err());
        assert!(parse_duration("abc").is_err());
    }
}
