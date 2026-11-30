use std::fmt;

/// Erreur de lexing ou de parsing, avec sa position dans le texte.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl JsonError {
    pub fn new(message: impl Into<String>, line: usize, column: usize) -> Self {
        JsonError {
            message: message.into(),
            line,
            column,
        }
    }
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (ligne {}, colonne {})", self.message, self.line, self.column)
    }
}

impl std::error::Error for JsonError {}