use crate::serialize::{escape_string, format_number};
use crate::value::JsonValue;

impl JsonValue {
    /// Sérialise en JSON indenté. `indent` = nombre d'espaces par niveau.
    pub fn to_json_pretty(&self, indent: usize) -> String {
        let mut out = String::new();
        write_pretty(self, indent, 0, &mut out);
        out
    }
}

fn write_pretty(value: &JsonValue, indent: usize, depth: usize, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(&b.to_string()),
        JsonValue::Number(n) => out.push_str(&format_number(*n)),
        JsonValue::String(s) => out.push_str(&escape_string(s)),
        JsonValue::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                push_indent(out, indent * (depth + 1));
                write_pretty(item, indent, depth + 1, out);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            push_indent(out, indent * depth);
            out.push(']');
        }
        JsonValue::Object(fields) => {
            if fields.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (i, (key, val)) in fields.iter().enumerate() {
                push_indent(out, indent * (depth + 1));
                out.push_str(&escape_string(key));
                out.push_str(": ");
                write_pretty(val, indent, depth + 1, out);
                if i + 1 < fields.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            push_indent(out, indent * depth);
            out.push('}');
        }
    }
}

fn push_indent(out: &mut String, spaces: usize) {
    out.push_str(&" ".repeat(spaces));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exemple() -> JsonValue {
        JsonValue::Object(vec![
            (
                "a".to_string(),
                JsonValue::Array(vec![JsonValue::Number(1.0), JsonValue::Number(2.0)]),
            ),
            ("b".to_string(), JsonValue::String("x".to_string())),
        ])
    }

    #[test]
    fn indentation_2() {
        let attendu = r#"{
  "a": [
    1,
    2
  ],
  "b": "x"
}"#;
        assert_eq!(exemple().to_json_pretty(2), attendu);
    }

    #[test]
    fn indentation_4() {
        let v = JsonValue::Array(vec![JsonValue::Null]);
        assert_eq!(v.to_json_pretty(4), "[\n    null\n]");
    }

    #[test]
    fn conteneurs_vides() {
        let v = JsonValue::Object(vec![("a".to_string(), JsonValue::Array(vec![]))]);
        assert_eq!(v.to_json_pretty(2), "{\n  \"a\": []\n}");
    }
}