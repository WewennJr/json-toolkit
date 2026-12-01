use crate::value::JsonValue;
use std::fmt;

/// Une étape d'un chemin : une clé d'objet ou un indice de tableau.
#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    Key(String),
    Index(usize),
}

/// Erreur dans l'écriture d'un chemin.
#[derive(Debug, Clone, PartialEq)]
pub struct PathError {
    pub message: String,
    /// Position (à partir de 1) dans le chemin.
    pub position: usize,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (position {})", self.message, self.position)
    }
}

impl std::error::Error for PathError {}

fn err(message: impl Into<String>, position: usize) -> PathError {
    PathError {
        message: message.into(),
        position,
    }
}

/// Transforme `a.b[0]["clé avec espace"]` en liste de segments.
/// `""` et `"."` désignent la racine.
pub fn parse_path(path: &str) -> Result<Vec<Segment>, PathError> {
    let chars: Vec<char> = path.chars().collect();
    let mut segments = Vec::new();
    let mut i = 0;

    if path == "." {
        return Ok(segments);
    }

    while i < chars.len() {
        match chars[i] {
            '[' => {
                i += 1;
                segments.push(read_bracket(&chars, &mut i)?);
            }
            '.' => {
                i += 1;
                match chars.get(i) {
                    None | Some('.') | Some('[') => {
                        return Err(err("clé attendue après '.'", i + 1));
                    }
                    _ => segments.push(Segment::Key(read_key(&chars, &mut i))),
                }
            }
            // Une clé sans point n'est permise qu'au tout début : `a.b`, pas `[0]b`.
            _ if i == 0 => segments.push(Segment::Key(read_key(&chars, &mut i))),
            other => {
                return Err(err(
                    format!("'.' ou '[' attendu, trouvé '{}'", other),
                    i + 1,
                ));
            }
        }
    }

    Ok(segments)
}

/// Lit une clé "nue" : tout jusqu'au prochain '.' ou '['.
fn read_key(chars: &[char], i: &mut usize) -> String {
    let start = *i;
    while *i < chars.len() && chars[*i] != '.' && chars[*i] != '[' {
        *i += 1;
    }
    chars[start..*i].iter().collect()
}

/// Lit le contenu d'un `[...]` (le `[` est déjà consommé), `]` compris.
fn read_bracket(chars: &[char], i: &mut usize) -> Result<Segment, PathError> {
    let segment = match chars.get(*i) {
        Some('"') => {
            *i += 1;
            let mut key = String::new();
            loop {
                match chars.get(*i) {
                    None => return Err(err("chaîne non terminée", *i + 1)),
                    Some('"') => {
                        *i += 1;
                        break;
                    }
                    Some('\\') => match chars.get(*i + 1) {
                        Some(&c) if c == '"' || c == '\\' => {
                            key.push(c);
                            *i += 2;
                        }
                        _ => {
                            return Err(err(
                                "échappement invalide (seuls \\\" et \\\\ sont permis)",
                                *i + 1,
                            ));
                        }
                    },
                    Some(&c) => {
                        key.push(c);
                        *i += 1;
                    }
                }
            }
            Segment::Key(key)
        }
        Some(c) if c.is_ascii_digit() => {
            let start = *i;
            while matches!(chars.get(*i), Some(c) if c.is_ascii_digit()) {
                *i += 1;
            }
            let text: String = chars[start..*i].iter().collect();
            let n = text
                .parse::<usize>()
                .map_err(|_| err("indice trop grand", start + 1))?;
            Segment::Index(n)
        }
        Some(c) => {
            return Err(err(
                format!("indice ou chaîne entre guillemets attendu, trouvé '{}'", c),
                *i + 1,
            ));
        }
        None => return Err(err("indice attendu après '['", *i + 1)),
    };

    match chars.get(*i) {
        Some(']') => {
            *i += 1;
            Ok(segment)
        }
        _ => Err(err("']' attendu", *i + 1)),
    }
}

/// Opération inverse de `parse_path` : segments → texte (`.` pour la racine).
pub fn format_path(segments: &[Segment]) -> String {
    if segments.is_empty() {
        return ".".to_string();
    }

    let mut out = String::new();
    for segment in segments {
        match segment {
            Segment::Index(n) => out.push_str(&format!("[{}]", n)),
            Segment::Key(k) if is_simple_key(k) => {
                if !out.is_empty() {
                    out.push('.');
                }
                out.push_str(k);
            }
            Segment::Key(k) => {
                out.push_str("[\"");
                for c in k.chars() {
                    if c == '"' || c == '\\' {
                        out.push('\\');
                    }
                    out.push(c);
                }
                out.push_str("\"]");
            }
        }
    }
    out
}

/// Une clé peut s'écrire sans guillemets si elle n'est pas vide et ne contient
/// aucun caractère spécial.
fn is_simple_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| !matches!(c, '.' | '[' | ']' | '"' | '\\'))
}

/// Cherche une clé dans les champs d'un objet. Si elle apparaît plusieurs fois,
/// la dernière gagne (comme `JSON.parse` en JavaScript).
pub(crate) fn lookup<'a>(fields: &'a [(String, JsonValue)], key: &str) -> Option<&'a JsonValue> {
    fields.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
}

impl JsonValue {
    /// Descend dans la valeur en suivant les segments. `None` si le chemin n'existe pas.
    pub fn get_path(&self, segments: &[Segment]) -> Option<&JsonValue> {
        let mut current = self;
        for segment in segments {
            current = match (segment, current) {
                (Segment::Key(k), JsonValue::Object(fields)) => lookup(fields, k)?,
                (Segment::Index(i), JsonValue::Array(items)) => items.get(*i)?,
                _ => return None,
            };
        }
        Some(current)
    }

    /// Raccourci : parse le chemin puis le suit.
    /// `Err` si le chemin est mal écrit, `Ok(None)` s'il n'existe pas dans la valeur.
    pub fn query(&self, path: &str) -> Result<Option<&JsonValue>, PathError> {
        let segments = parse_path(path)?;
        Ok(self.get_path(&segments))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn key(s: &str) -> Segment {
        Segment::Key(s.to_string())
    }

    #[test]
    fn parse_chemins_simples() {
        assert_eq!(parse_path("").unwrap(), vec![]);
        assert_eq!(parse_path(".").unwrap(), vec![]);
        assert_eq!(parse_path("a").unwrap(), vec![key("a")]);
        assert_eq!(parse_path(".a").unwrap(), vec![key("a")]);
        assert_eq!(
            parse_path("a.b[0].c").unwrap(),
            vec![key("a"), key("b"), Segment::Index(0), key("c")]
        );
        assert_eq!(
            parse_path("[2][10]").unwrap(),
            vec![Segment::Index(2), Segment::Index(10)]
        );
    }

    #[test]
    fn parse_cles_entre_guillemets() {
        assert_eq!(
            parse_path(r#"a["x y"].b"#).unwrap(),
            vec![key("a"), key("x y"), key("b")]
        );
        assert_eq!(parse_path(r#"["a.b"]"#).unwrap(), vec![key("a.b")]);
        assert_eq!(parse_path(r#"["q\"\\"]"#).unwrap(), vec![key("q\"\\")]);
        assert_eq!(parse_path(r#"[""]"#).unwrap(), vec![key("")]);
    }

    #[test]
    fn parse_erreurs() {
        for p in ["a..b", "a.", ".a.", "a[", "a[x]", "a[-1]", "a[0", "[0]b", r#"a["x"#, r#"["\n"]"#] {
            assert!(parse_path(p).is_err(), "devrait échouer : {:?}", p);
        }
    }

    #[test]
    fn position_de_l_erreur() {
        assert_eq!(parse_path("a[x]").unwrap_err().position, 3);
    }

    #[test]
    fn aller_retour_format() {
        let segments = vec![
            key("a"),
            Segment::Index(0),
            key("x y"),
            key("point.dans.la.clé"),
            key(""),
            key("guillemet\""),
            Segment::Index(3),
        ];
        let texte = format_path(&segments);
        assert_eq!(parse_path(&texte).unwrap(), segments);
        assert_eq!(format_path(&[]), ".");
        assert_eq!(format_path(&[key("a"), key("b"), Segment::Index(1)]), "a.b[1]");
    }

    #[test]
    fn acces() {
        let v = parse(r#"{"a": {"b": [10, {"c": "ok"}]}, "k e y": true}"#).unwrap();
        assert_eq!(v.query("a.b[0]").unwrap(), Some(&JsonValue::Number(10.0)));
        assert_eq!(
            v.query("a.b[1].c").unwrap(),
            Some(&JsonValue::String("ok".to_string()))
        );
        assert_eq!(v.query(r#"["k e y"]"#).unwrap(), Some(&JsonValue::Bool(true)));
        assert_eq!(v.query(".").unwrap(), Some(&v));
    }

    #[test]
    fn chemin_inexistant() {
        let v = parse(r#"{"a": [1]}"#).unwrap();
        assert_eq!(v.query("b").unwrap(), None);
        assert_eq!(v.query("a[5]").unwrap(), None);
        assert_eq!(v.query("a.x").unwrap(), None); // clé sur un tableau
        assert_eq!(v.query("a[0][0]").unwrap(), None); // indice sur un nombre
        assert!(v.query("a[").is_err());
    }

    #[test]
    fn cle_dupliquee_derniere_gagne() {
        let v = parse(r#"{"a": 1, "a": 2}"#).unwrap();
        assert_eq!(v.query("a").unwrap(), Some(&JsonValue::Number(2.0)));
    }
}