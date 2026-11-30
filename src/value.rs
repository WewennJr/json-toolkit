/// Représente n'importe quelle valeur JSON.
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    /// Nom du type, utile pour les messages d'erreur plus tard.
    pub fn type_name(&self) -> &'static str {
        match self {
            JsonValue::Null => "null",
            JsonValue::Bool(_) => "bool",
            JsonValue::Number(_) => "number",
            JsonValue::String(_) => "string",
            JsonValue::Array(_) => "array",
            JsonValue::Object(_) => "object",
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, JsonValue::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_names() {
        assert_eq!(JsonValue::Null.type_name(), "null");
        assert_eq!(JsonValue::Number(1.5).type_name(), "number");
        assert_eq!(JsonValue::Array(vec![]).type_name(), "array");
    }

    #[test]
    fn nested_structure() {
        let v = JsonValue::Object(vec![
            ("nom".to_string(), JsonValue::String("Ewenn".to_string())),
            ("tags".to_string(), JsonValue::Array(vec![JsonValue::Bool(true)])),
        ]);
        assert!(!v.is_null());
        assert_eq!(v.type_name(), "object");
    }
}