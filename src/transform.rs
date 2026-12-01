use crate::value::JsonValue;

impl JsonValue {
    /// Renvoie une copie dont les clés de tous les objets sont triées (ordre alphabétique,
    /// récursivement). L'ordre des tableaux ne change pas.
    pub fn sorted(&self) -> JsonValue {
        match self {
            JsonValue::Array(items) => JsonValue::Array(items.iter().map(|v| v.sorted()).collect()),
            JsonValue::Object(fields) => {
                let mut sorted: Vec<(String, JsonValue)> = fields
                    .iter()
                    .map(|(k, v)| (k.clone(), v.sorted()))
                    .collect();
                // `sort_by` est stable : deux clés identiques gardent leur ordre d'origine.
                sorted.sort_by(|a, b| a.0.cmp(&b.0));
                JsonValue::Object(sorted)
            }
            other => other.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parse;

    #[test]
    fn tri_recursif() {
        let v = parse(r#"{"b": 1, "a": {"z": 1, "y": [{"d": 1, "c": 2}]}}"#).unwrap();
        assert_eq!(
            v.sorted().to_json(),
            r#"{"a":{"y":[{"c":2,"d":1}],"z":1},"b":1}"#
        );
    }

    #[test]
    fn tableaux_non_tries() {
        let v = parse("[3, 1, 2]").unwrap();
        assert_eq!(v.sorted().to_json(), "[3,1,2]");
    }

    #[test]
    fn original_intact() {
        let v = parse(r#"{"b": 1, "a": 2}"#).unwrap();
        let _ = v.sorted();
        assert_eq!(v.to_json(), r#"{"b":1,"a":2}"#);
    }
}