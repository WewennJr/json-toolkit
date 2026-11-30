use crate::value::JsonValue;

impl JsonValue {
    /// Sérialise la valeur en JSON compact (sans espaces).
    pub fn to_json(&self) -> String {
        match self {
            JsonValue::Null => "null".to_string(),
            JsonValue::Bool(b) => b.to_string(),
            JsonValue::Number(n) => format_number(*n),
            JsonValue::String(s) => escape_string(s),
            JsonValue::Array(items) => {
                let parts: Vec<String> = items.iter().map(|v| v.to_json()).collect();
                format!("[{}]", parts.join(","))
            }
            JsonValue::Object(fields) => {
                let parts: Vec<String> = fields
                    .iter()
                    .map(|(k, v)| format!("{}:{}", escape_string(k), v.to_json()))
                    .collect();
                format!("{{{}}}", parts.join(","))
            }
        }
    }
}

pub(crate) fn format_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        (n as i64).to_string()
    } else {
        n.to_string()
    }
}

pub(crate) fn escape_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalaires() {
        assert_eq!(JsonValue::Null.to_json(), "null");
        assert_eq!(JsonValue::Bool(false).to_json(), "false");
        assert_eq!(JsonValue::Number(3.0).to_json(), "3");
        assert_eq!(JsonValue::Number(2.5).to_json(), "2.5");
        assert_eq!(JsonValue::Number(-7.0).to_json(), "-7");
    }

    #[test]
    fn chaine_avec_echappement() {
        let v = JsonValue::String("a\"b\\c\nd".to_string());
        assert_eq!(v.to_json(), r#""a\"b\\c\nd""#);
    }

    #[test]
    fn tableau_et_objet() {
        let v = JsonValue::Object(vec![
            ("a".to_string(), JsonValue::Array(vec![JsonValue::Null, JsonValue::Number(1.0)])),
            ("b".to_string(), JsonValue::String("x".to_string())),
        ]);
        assert_eq!(v.to_json(), r#"{"a":[null,1],"b":"x"}"#);
    }

    #[test]
    fn vides() {
        assert_eq!(JsonValue::Array(vec![]).to_json(), "[]");
        assert_eq!(JsonValue::Object(vec![]).to_json(), "{}");
    }
}