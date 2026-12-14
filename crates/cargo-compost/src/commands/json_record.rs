use std::io::{self, BufRead, Read};

use anyhow::{Result, ensure};
use serde::de::DeserializeOwned;

// Large snapshots include complete layout trees. Bound each record independently
// so a long profiling session can still be streamed without a whole-file limit.
pub(super) const RECORD_BYTES: usize = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 256;

pub(super) fn read(reader: &mut impl BufRead) -> io::Result<Option<String>> {
    read_with_limit(reader, RECORD_BYTES as u64)
}

fn read_with_limit(reader: &mut impl BufRead, limit: u64) -> io::Result<Option<String>> {
    let mut line = String::new();
    let bytes = reader.take(limit + 1).read_line(&mut line)?;
    if bytes as u64 > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "JSON record exceeds the byte limit",
        ));
    }
    Ok((bytes != 0).then_some(line))
}

pub(super) fn parse<T: DeserializeOwned>(line: &str) -> Result<T> {
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    for byte in line.bytes() {
        if escaped {
            escaped = false;
        } else if quoted {
            match byte {
                b'\\' => escaped = true,
                b'"' => quoted = false,
                _ => {}
            }
        } else {
            match byte {
                b'"' => quoted = true,
                b'{' | b'[' => {
                    depth += 1;
                    ensure!(
                        depth <= MAX_DEPTH,
                        "JSON record exceeds {MAX_DEPTH} nesting levels"
                    );
                }
                b'}' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    let mut deserializer = serde_json::Deserializer::from_str(line);
    deserializer.disable_recursion_limit();
    let value = T::deserialize(&mut deserializer)?;
    deserializer.end()?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn record_reader_bounds_unterminated_input_and_accepts_a_final_record() {
        let mut input = &b"1234"[..];
        assert_eq!(
            read_with_limit(&mut input, 4).unwrap().as_deref(),
            Some("1234")
        );
        assert!(read_with_limit(&mut input, 4).unwrap().is_none());
        let mut input = &b"123456789"[..];
        assert_eq!(
            read_with_limit(&mut input, 4).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(input, b"6789");
    }

    #[test]
    fn records_support_deep_trees_and_reject_trailing_values() {
        let nested = format!("{}null{}", "[".repeat(180), "]".repeat(180));
        assert!(parse::<Value>(&nested).is_ok());
        assert!(parse::<Value>(&format!("{}null{}", "[".repeat(257), "]".repeat(257))).is_err());
        let text = serde_json::to_string(&format!("quoted: \" {}", "[".repeat(270))).unwrap();
        assert!(parse::<String>(&text).is_ok());
        assert!(parse::<Value>("{} {}").is_err());
    }
}
