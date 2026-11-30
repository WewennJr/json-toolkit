use crate::error::JsonError;
use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,
    Colon,
    Comma,
    Null,
    True,
    False,
    Number(f64),
    String(String),
}

/// Un token avec la position où il commence.
#[derive(Debug, Clone, PartialEq)]
pub struct Spanned {
    pub token: Token,
    pub line: usize,
    pub column: usize,
}

/// Découpe `input` en tokens.
pub fn tokenize(input: &str) -> Result<Vec<Spanned>, JsonError> {
    Lexer::new(input).run()
}

struct Lexer<'a> {
    chars: Peekable<Chars<'a>>,
    line: usize,
    column: usize,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Lexer {
            chars: input.chars().peekable(),
            line: 1,
            column: 1,
        }
    }

    /// Regarde le prochain caractère sans le consommer.
    fn peek(&mut self) -> Option<char> {
        self.chars.peek().copied()
    }

    /// Consomme le prochain caractère et met à jour la position.
    fn advance(&mut self) -> Option<char> {
        let c = self.chars.next()?;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(c)
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.advance();
        }
    }

    fn run(mut self) -> Result<Vec<Spanned>, JsonError> {
        let mut tokens = Vec::new();

        loop {
            self.skip_whitespace();
            let (line, column) = (self.line, self.column);

            let c = match self.peek() {
                Some(c) => c,
                None => break,
            };

            let token = match c {
                '{' => {
                    self.advance();
                    Token::LeftBrace
                }
                '}' => {
                    self.advance();
                    Token::RightBrace
                }
                '[' => {
                    self.advance();
                    Token::LeftBracket
                }
                ']' => {
                    self.advance();
                    Token::RightBracket
                }
                ':' => {
                    self.advance();
                    Token::Colon
                }
                ',' => {
                    self.advance();
                    Token::Comma
                }
                '"' => Token::String(self.read_string()?),
                '-' | '0'..='9' => Token::Number(self.read_number()?),
                c if c.is_ascii_alphabetic() => self.read_keyword()?,
                other => {
                    return Err(JsonError::new(
                        format!("caractère inattendu '{}'", other),
                        line,
                        column,
                    ));
                }
            };

            tokens.push(Spanned { token, line, column });
        }

        Ok(tokens)
    }

    fn read_keyword(&mut self) -> Result<Token, JsonError> {
        let (line, column) = (self.line, self.column);
        let mut word = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() {
                word.push(c);
                self.advance();
            } else {
                break;
            }
        }
        match word.as_str() {
            "true" => Ok(Token::True),
            "false" => Ok(Token::False),
            "null" => Ok(Token::Null),
            _ => Err(JsonError::new(
                format!("mot-clé inconnu '{}'", word),
                line,
                column,
            )),
        }
    }

    fn read_string(&mut self) -> Result<String, JsonError> {
        let (start_line, start_column) = (self.line, self.column);
        self.advance(); // guillemet ouvrant
        let mut out = String::new();

        loop {
            let (line, column) = (self.line, self.column);
            match self.advance() {
                None => {
                    return Err(JsonError::new(
                        "chaîne non terminée",
                        start_line,
                        start_column,
                    ));
                }
                Some('"') => return Ok(out),
                Some('\\') => match self.advance() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\u{0008}'),
                    Some('f') => out.push('\u{000C}'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => out.push(self.read_unicode_escape(line, column)?),
                    Some(other) => {
                        return Err(JsonError::new(
                            format!("échappement invalide '\\{}'", other),
                            line,
                            column,
                        ));
                    }
                    None => {
                        return Err(JsonError::new(
                            "chaîne non terminée",
                            start_line,
                            start_column,
                        ));
                    }
                },
                Some(c) if (c as u32) < 0x20 => {
                    return Err(JsonError::new(
                        "caractère de contrôle interdit dans une chaîne",
                        line,
                        column,
                    ));
                }
                Some(c) => out.push(c),
            }
        }
    }

    /// Lit 4 chiffres hexadécimaux (après un `\u`).
    fn read_hex4(&mut self, line: usize, column: usize) -> Result<u32, JsonError> {
        let mut value = 0;
        for _ in 0..4 {
            let digit = self
                .advance()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| {
                    JsonError::new(
                        "séquence \\u invalide (4 chiffres hexadécimaux attendus)",
                        line,
                        column,
                    )
                })?;
            value = value * 16 + digit;
        }
        Ok(value)
    }

    /// Gère `\uXXXX`, y compris les paires de substitution (emojis, etc.).
    fn read_unicode_escape(&mut self, line: usize, column: usize) -> Result<char, JsonError> {
        let first = self.read_hex4(line, column)?;
        let invalid = || JsonError::new("séquence \\u invalide", line, column);

        let code = if (0xD800..=0xDBFF).contains(&first) {
            // Premier moitié d'une paire : une seconde \uXXXX doit suivre.
            if self.advance() != Some('\\') || self.advance() != Some('u') {
                return Err(invalid());
            }
            let second = self.read_hex4(line, column)?;
            if !(0xDC00..=0xDFFF).contains(&second) {
                return Err(invalid());
            }
            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
        } else if (0xDC00..=0xDFFF).contains(&first) {
            return Err(invalid());
        } else {
            first
        };

        char::from_u32(code).ok_or_else(invalid)
    }

    /// Consomme des chiffres, les ajoute à `text`, renvoie combien il y en avait.
    fn take_digits(&mut self, text: &mut String) -> usize {
        let mut count = 0;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                text.push(c);
                self.advance();
                count += 1;
            } else {
                break;
            }
        }
        count
    }

    /// Nombre JSON : -? (0 | [1-9][0-9]*) (. [0-9]+)? ([eE] [+-]? [0-9]+)?
    fn read_number(&mut self) -> Result<f64, JsonError> {
        let (line, column) = (self.line, self.column);
        let mut text = String::new();

        if self.peek() == Some('-') {
            text.push('-');
            self.advance();
        }

        match self.peek() {
            Some('0') => {
                text.push('0');
                self.advance();
            }
            Some('1'..='9') => {
                self.take_digits(&mut text);
            }
            _ => return Err(JsonError::new("chiffre attendu", line, column)),
        }

        if self.peek() == Some('.') {
            text.push('.');
            self.advance();
            if self.take_digits(&mut text) == 0 {
                return Err(JsonError::new("chiffre attendu après '.'", line, column));
            }
        }

        if matches!(self.peek(), Some('e' | 'E')) {
            text.push('e');
            self.advance();
            if let Some(sign @ ('+' | '-')) = self.peek() {
                text.push(sign);
                self.advance();
            }
            if self.take_digits(&mut text) == 0 {
                return Err(JsonError::new("chiffre attendu dans l'exposant", line, column));
            }
        }

        match text.parse::<f64>() {
            Ok(n) if n.is_finite() => Ok(n),
            _ => Err(JsonError::new("nombre invalide ou trop grand", line, column)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(input: &str) -> Vec<Token> {
        tokenize(input)
            .unwrap()
            .into_iter()
            .map(|s| s.token)
            .collect()
    }

    #[test]
    fn structure_simple() {
        assert_eq!(
            toks(r#"{"a": [1, true, null]}"#),
            vec![
                Token::LeftBrace,
                Token::String("a".to_string()),
                Token::Colon,
                Token::LeftBracket,
                Token::Number(1.0),
                Token::Comma,
                Token::True,
                Token::Comma,
                Token::Null,
                Token::RightBracket,
                Token::RightBrace,
            ]
        );
    }

    #[test]
    fn nombres() {
        assert_eq!(toks("0"), vec![Token::Number(0.0)]);
        assert_eq!(toks("3.14"), vec![Token::Number(3.14)]);
        assert_eq!(toks("-12.5e2"), vec![Token::Number(-1250.0)]);
        assert_eq!(toks("2E+3"), vec![Token::Number(2000.0)]);
    }

    #[test]
    fn echappements() {
        assert_eq!(
            toks(r#""a\n\u00e9""#),
            vec![Token::String("a\né".to_string())]
        );
    }

    #[test]
    fn paire_de_substitution() {
        assert_eq!(
            toks(r#""\ud83d\ude00""#),
            vec![Token::String("😀".to_string())]
        );
    }

    #[test]
    fn positions() {
        let tokens = tokenize("[\n  1]").unwrap();
        assert_eq!((tokens[1].line, tokens[1].column), (2, 3));
    }

    #[test]
    fn erreur_avec_position() {
        let err = tokenize("[\n  @]").unwrap_err();
        assert_eq!((err.line, err.column), (2, 3));
    }

    #[test]
    fn erreurs_diverses() {
        assert!(tokenize("\"abc").is_err()); // chaîne non terminée
        assert!(tokenize("-").is_err());
        assert!(tokenize("1.").is_err());
        assert!(tokenize("1e").is_err());
        assert!(tokenize("tru").is_err());
        assert!(tokenize("1e999").is_err());
        assert!(tokenize(r#""\x""#).is_err());
        assert!(tokenize("\"a\nb\"").is_err()); // retour ligne brut interdit
    }
}