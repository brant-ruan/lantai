//! Reading a JSON object out of model output. Pure logic.
//!
//! Models wrap JSON in code fences or prose and now and then break its syntax in small,
//! predictable ways. The output is parsed as is first; only when that fails is a repaired
//! copy tried, so valid output is never touched.

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;

/// The outermost JSON object in model output. Tolerates code fences and extra text around it.
pub fn extract_json_object(output: &str) -> Result<&str> {
    let start = output.find('{').context("no JSON object in the output")?;
    let end = output.rfind('}').context("no JSON object in the output")?;
    anyhow::ensure!(end > start, "no complete JSON object in the output");
    Ok(&output[start..=end])
}

/// Parse the outermost JSON object in model output, repairing common slips if needed.
/// On failure the error is the one from the output as written.
pub fn parse_json_object<T: DeserializeOwned>(output: &str) -> Result<T> {
    let json = extract_json_object(output)?;
    match serde_json::from_str(json) {
        Ok(value) => Ok(value),
        Err(err) => serde_json::from_str(&repair(json)).map_err(|_| err.into()),
    }
}

/// Fix slips that are never valid JSON, outside string literals only:
/// - a bare label such as `T3` or `S12` where a number belongs (models copy the labels
///   of the material: `"turns": [T3]`) becomes the number;
/// - a trailing comma before `]` or `}` is dropped.
fn repair(json: &str) -> String {
    let chars: Vec<char> = json.chars().collect();
    let mut out = String::with_capacity(json.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
                i += 1;
            }
            ',' if next_significant(&chars, i + 1).is_some_and(|n| n == ']' || n == '}') => {
                i += 1;
            }
            c if c.is_ascii_alphabetic()
                && chars.get(i + 1).is_some_and(char::is_ascii_digit)
                && !chars[..i].last().is_some_and(char::is_ascii_alphanumeric) =>
            {
                let digits_end = (i + 1..chars.len())
                    .find(|&j| !chars[j].is_ascii_digit())
                    .unwrap_or(chars.len());
                if chars.get(digits_end).is_some_and(char::is_ascii_alphabetic) {
                    // Not a label followed by a number: leave it as it is.
                    out.push(c);
                    i += 1;
                } else {
                    out.extend(&chars[i + 1..digits_end]);
                    i = digits_end;
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

fn next_significant(chars: &[char], from: usize) -> Option<char> {
    chars[from..].iter().copied().find(|c| !c.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn valid_output_is_parsed_as_written() {
        let v: Value = parse_json_object("```json\n{\"a\": [1, 2]}\n```").unwrap();
        assert_eq!(v, json!({"a": [1, 2]}));
        assert!(parse_json_object::<Value>("no json here").is_err());
    }

    #[test]
    fn bare_labels_become_numbers_outside_strings() {
        let out = r#"{
  "decisions": [
    {
      "text": "kept T3 and [T4, S5] as written",
      "turns": [T3, t4,S12]
    }
  ]
}"#;
        let v: Value = parse_json_object(out).unwrap();
        assert_eq!(
            v,
            json!({"decisions": [{"text": "kept T3 and [T4, S5] as written", "turns": [3, 4, 12]}]})
        );
    }

    #[test]
    fn trailing_commas_are_dropped() {
        let v: Value = parse_json_object(r#"{"a": [1, 2, ], "b": "x,]",}"#).unwrap();
        assert_eq!(v, json!({"a": [1, 2], "b": "x,]"}));
    }

    #[test]
    fn escaped_quotes_keep_the_string_open() {
        let v: Value = parse_json_object(r#"{"a": "say \"T3,]\" here", "b": [T1,]}"#).unwrap();
        assert_eq!(v, json!({"a": "say \"T3,]\" here", "b": [1]}));
    }

    #[test]
    fn unrepairable_output_reports_the_original_error() {
        let err = parse_json_object::<Value>(r#"{"a": [T1 T2]}"#).unwrap_err();
        assert!(format!("{err}").contains("line 1 column 8"), "{err}");
    }
}
