use crate::value::JsonValue;
use std::fmt;

/// Statistiques sur une valeur JSON.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Stats {
    pub nulls: usize,
    pub bools: usize,
    pub numbers: usize,
    pub strings: usize,
    pub arrays: usize,
    pub objects: usize,
    /// Nombre total de clés dans tous les objets.
    pub keys: usize,
    /// Profondeur max : 0 pour une valeur simple, 1 pour `[1]`, etc.
    pub max_depth: usize,
}

impl Stats {
    pub fn total(&self) -> usize {
        self.nulls + self.bools + self.numbers + self.strings + self.arrays + self.objects
    }
}

impl fmt::Display for Stats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "valeurs        : {}", self.total())?;
        writeln!(f, "  {:<12}: {}", "null", self.nulls)?;
        writeln!(f, "  {:<12}: {}", "booléens", self.bools)?;
        writeln!(f, "  {:<12}: {}", "nombres", self.numbers)?;
        writeln!(f, "  {:<12}: {}", "chaînes", self.strings)?;
        writeln!(f, "  {:<12}: {}", "tableaux", self.arrays)?;
        writeln!(f, "  {:<12}: {}", "objets", self.objects)?;
        writeln!(f, "clés d'objets  : {}", self.keys)?;
        write!(f, "profondeur max : {}", self.max_depth)
    }
}

impl JsonValue {
    pub fn stats(&self) -> Stats {
        let mut stats = Stats::default();
        walk(self, 0, &mut stats);
        stats
    }
}

fn walk(value: &JsonValue, depth: usize, stats: &mut Stats) {
    stats.max_depth = stats.max_depth.max(depth);

    match value {
        JsonValue::Null => stats.nulls += 1,
        JsonValue::Bool(_) => stats.bools += 1,
        JsonValue::Number(_) => stats.numbers += 1,
        JsonValue::String(_) => stats.strings += 1,
        JsonValue::Array(items) => {
            stats.arrays += 1;
            for item in items {
                walk(item, depth + 1, stats);
            }
        }
        JsonValue::Object(fields) => {
            stats.objects += 1;
            stats.keys += fields.len();
            for (_, v) in fields {
                walk(v, depth + 1, stats);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parse;

    #[test]
    fn comptage() {
        let v = parse(r#"{"a": [1, "x", null], "b": true}"#).unwrap();
        let s = v.stats();
        assert_eq!(s.objects, 1);
        assert_eq!(s.arrays, 1);
        assert_eq!(s.numbers, 1);
        assert_eq!(s.strings, 1);
        assert_eq!(s.nulls, 1);
        assert_eq!(s.bools, 1);
        assert_eq!(s.keys, 2);
        assert_eq!(s.total(), 6);
        assert_eq!(s.max_depth, 2);
    }

    #[test]
    fn valeur_simple() {
        let s = parse("42").unwrap().stats();
        assert_eq!(s.total(), 1);
        assert_eq!(s.max_depth, 0);
    }

    #[test]
    fn affichage() {
        let texte = parse("[[1]]").unwrap().stats().to_string();
        assert!(texte.contains("tableaux    : 2"), "{texte}");
        assert!(texte.ends_with("profondeur max : 2"), "{texte}");
    }
}