use crate::path::{format_path, lookup, Segment};
use crate::value::JsonValue;
use std::collections::HashSet;
use std::fmt;

/// Une différence entre deux documents JSON.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Added { path: String, value: JsonValue },
    Removed { path: String, value: JsonValue },
    Changed { path: String, old: JsonValue, new: JsonValue },
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Change::Added { path, value } => write!(f, "+ {}: {}", path, value.to_json()),
            Change::Removed { path, value } => write!(f, "- {}: {}", path, value.to_json()),
            Change::Changed { path, old, new } => {
                write!(f, "~ {}: {} -> {}", path, old.to_json(), new.to_json())
            }
        }
    }
}

/// Liste les différences pour passer de `old` à `new`.
/// L'ordre des clés d'un objet est ignoré ; les tableaux sont comparés indice par indice.
pub fn diff(old: &JsonValue, new: &JsonValue) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut path = Vec::new();
    walk(old, new, &mut path, &mut changes);
    changes
}

fn walk(old: &JsonValue, new: &JsonValue, path: &mut Vec<Segment>, out: &mut Vec<Change>) {
    match (old, new) {
        (JsonValue::Object(a), JsonValue::Object(b)) => {
            let mut seen = HashSet::new();

            // Clés de `old` : communes (on descend) ou supprimées.
            for (key, _) in a {
                if !seen.insert(key.as_str()) {
                    continue; // clé dupliquée déjà traitée
                }
                path.push(Segment::Key(key.clone()));
                match (lookup(a, key), lookup(b, key)) {
                    (Some(x), Some(y)) => walk(x, y, path, out),
                    (Some(x), None) => out.push(Change::Removed {
                        path: format_path(path),
                        value: x.clone(),
                    }),
                    _ => {}
                }
                path.pop();
            }

            // Clés qui n'existent que dans `new` : ajoutées.
            for (key, _) in b {
                if !seen.insert(key.as_str()) {
                    continue;
                }
                if let Some(y) = lookup(b, key) {
                    path.push(Segment::Key(key.clone()));
                    out.push(Change::Added {
                        path: format_path(path),
                        value: y.clone(),
                    });
                    path.pop();
                }
            }
        }
        (JsonValue::Array(a), JsonValue::Array(b)) => {
            for i in 0..a.len().max(b.len()) {
                path.push(Segment::Index(i));
                match (a.get(i), b.get(i)) {
                    (Some(x), Some(y)) => walk(x, y, path, out),
                    (Some(x), None) => out.push(Change::Removed {
                        path: format_path(path),
                        value: x.clone(),
                    }),
                    (None, Some(y)) => out.push(Change::Added {
                        path: format_path(path),
                        value: y.clone(),
                    }),
                    (None, None) => {}
                }
                path.pop();
            }
        }
        // Scalaires, ou types différents (tableau vs objet, nombre vs chaîne...).
        _ => {
            if old != new {
                out.push(Change::Changed {
                    path: format_path(path),
                    old: old.clone(),
                    new: new.clone(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn d(a: &str, b: &str) -> Vec<String> {
        diff(&parse(a).unwrap(), &parse(b).unwrap())
            .iter()
            .map(|c| c.to_string())
            .collect()
    }

    #[test]
    fn identiques() {
        assert!(d(r#"{"a":[1,{"b":null}]}"#, r#"{"a":[1,{"b":null}]}"#).is_empty());
    }

    #[test]
    fn ordre_des_cles_ignore() {
        assert!(d(r#"{"a":1,"b":2}"#, r#"{"b":2,"a":1}"#).is_empty());
    }

    #[test]
    fn valeur_modifiee() {
        assert_eq!(d(r#"{"a":1}"#, r#"{"a":2}"#), vec!["~ a: 1 -> 2"]);
    }

    #[test]
    fn cle_ajoutee_et_supprimee() {
        assert_eq!(
            d(r#"{"a":1,"b":2}"#, r#"{"a":1,"c":3}"#),
            vec!["- b: 2", "+ c: 3"]
        );
    }

    #[test]
    fn tableaux() {
        assert_eq!(
            d("[1,2,3]", "[1,5]"),
            vec!["~ [1]: 2 -> 5", "- [2]: 3"]
        );
        assert_eq!(d("[]", r#"["x"]"#), vec![r#"+ [0]: "x""#]);
    }

    #[test]
    fn chemin_imbrique() {
        assert_eq!(
            d(r#"{"a":{"b":[1]}}"#, r#"{"a":{"b":[2]}}"#),
            vec!["~ a.b[0]: 1 -> 2"]
        );
    }

    #[test]
    fn changement_de_type() {
        assert_eq!(
            d(r#"{"a":[1]}"#, r#"{"a":{"x":1}}"#),
            vec![r#"~ a: [1] -> {"x":1}"#]
        );
    }

    #[test]
    fn racine() {
        assert_eq!(d("1", "2"), vec!["~ .: 1 -> 2"]);
    }

    #[test]
    fn cle_speciale() {
        assert_eq!(
            d(r#"{"a b":1}"#, r#"{"a b":2}"#),
            vec!["~ a b: 1 -> 2"]
        );
        assert_eq!(
            d(r#"{"a.b":1}"#, r#"{"a.b":2}"#),
            vec![r#"~ ["a.b"]: 1 -> 2"#]
        );
    }
}