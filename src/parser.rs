use crate::error::JsonError;
use crate::lexer::{tokenize, Spanned, Token};
use crate::value::JsonValue;
use std::iter::Peekable;
use std::str::FromStr;
use std::vec::IntoIter;

/// Profondeur max d'imbrication, pour éviter un débordement de pile.
const MAX_DEPTH: usize = 128;

/// Parse un texte JSON complet en `JsonValue`.
pub fn parse(input: &str) -> Result<JsonValue, JsonError> {
    let tokens = tokenize(input)?;
    let mut parser = Parser {
        tokens: tokens.into_iter().peekable(),
        last: (1, 1),
    };

    let value = parser.parse_value(0)?;

    // Il ne doit rien rester après la valeur.
    if let Some(extra) = parser.advance() {
        return Err(JsonError::new(
            "contenu inattendu après la valeur",
            extra.line,
            extra.column,
        ));
    }
    Ok(value)
}

impl FromStr for JsonValue {
    type Err = JsonError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse(s)
    }
}

struct Parser {
    tokens: Peekable<IntoIter<Spanned>>,
    /// Position du dernier token lu, utilisée pour les erreurs de fin de texte.
    last: (usize, usize),
}

impl Parser {
    fn advance(&mut self) -> Option<Spanned> {
        let spanned = self.tokens.next()?;
        self.last = (spanned.line, spanned.column);
        Some(spanned)
    }

    fn peek_is(&mut self, wanted: &Token) -> bool {
        matches!(self.tokens.peek(), Some(s) if s.token == *wanted)
    }

    fn eof_error(&self, expected: &str) -> JsonError {
        JsonError::new(
            format!("fin du texte inattendue, {} attendu", expected),
            self.last.0,
            self.last.1,
        )
    }

    /// Consomme le prochain token, qui doit être exactement `wanted`.
    fn expect(&mut self, wanted: Token, name: &str) -> Result<(), JsonError> {
        match self.advance() {
            Some(s) if s.token == wanted => Ok(()),
            Some(s) => Err(JsonError::new(
                format!("{} attendu, trouvé {}", name, describe(&s.token)),
                s.line,
                s.column,
            )),
            None => Err(self.eof_error(name)),
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        let Spanned { token, line, column } = self
            .advance()
            .ok_or_else(|| self.eof_error("une valeur"))?;

        match token {
            Token::Null => Ok(JsonValue::Null),
            Token::True => Ok(JsonValue::Bool(true)),
            Token::False => Ok(JsonValue::Bool(false)),
            Token::Number(n) => Ok(JsonValue::Number(n)),
            Token::String(s) => Ok(JsonValue::String(s)),
            Token::LeftBracket | Token::LeftBrace if depth >= MAX_DEPTH => Err(JsonError::new(
                format!("imbrication trop profonde (max {})", MAX_DEPTH),
                line,
                column,
            )),
            Token::LeftBracket => self.parse_array(depth + 1),
            Token::LeftBrace => self.parse_object(depth + 1),
            other => Err(JsonError::new(
                format!("valeur attendue, trouvé {}", describe(&other)),
                line,
                column,
            )),
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        let mut items = Vec::new();

        if self.peek_is(&Token::RightBracket) {
            self.advance();
            return Ok(JsonValue::Array(items));
        }

        loop {
            items.push(self.parse_value(depth)?);

            match self.advance() {
                Some(Spanned { token: Token::Comma, .. }) => continue,
                Some(Spanned { token: Token::RightBracket, .. }) => {
                    return Ok(JsonValue::Array(items));
                }
                Some(s) => {
                    return Err(JsonError::new(
                        format!("',' ou ']' attendu, trouvé {}", describe(&s.token)),
                        s.line,
                        s.column,
                    ));
                }
                None => return Err(self.eof_error("',' ou ']'")),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        let mut fields = Vec::new();

        if self.peek_is(&Token::RightBrace) {
            self.advance();
            return Ok(JsonValue::Object(fields));
        }

        loop {
            let key = match self.advance() {
                Some(Spanned { token: Token::String(k), .. }) => k,
                Some(s) => {
                    return Err(JsonError::new(
                        format!("clé (chaîne) attendue, trouvé {}", describe(&s.token)),
                        s.line,
                        s.column,
                    ));
                }
                None => return Err(self.eof_error("une clé")),
            };

            self.expect(Token::Colon, "':'")?;
            let value = self.parse_value(depth)?;
            fields.push((key, value));

            match self.advance() {
                Some(Spanned { token: Token::Comma, .. }) => continue,
                Some(Spanned { token: Token::RightBrace, .. }) => {
                    return Ok(JsonValue::Object(fields));
                }
                Some(s) => {
                    return Err(JsonError::new(
                        format!("',' ou '}}' attendu, trouvé {}", describe(&s.token)),
                        s.line,
                        s.column,
                    ));
                }
                None => return Err(self.eof_error("',' ou '}'")),
            }
        }
    }
}

/// Description lisible d'un token, pour les messages d'erreur.
fn describe(token: &Token) -> String {
    match token {
        Token::LeftBrace => "'{'".to_string(),
        Token::RightBrace => "'}'".to_string(),
        Token::LeftBracket => "'['".to_string(),
        Token::RightBracket => "']'".to_string(),
        Token::Colon => "':'".to_string(),
        Token::Comma => "','".to_string(),
        Token::Null => "null".to_string(),
        Token::True => "true".to_string(),
        Token::False => "false".to_string(),
        Token::Number(n) => format!("le nombre {}", n),
        Token::String(s) => format!("la chaîne \"{}\"", s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalaires() {
        assert_eq!(parse("null").unwrap(), JsonValue::Null);
        assert_eq!(parse("  true ").unwrap(), JsonValue::Bool(true));
        assert_eq!(parse("42").unwrap(), JsonValue::Number(42.0));
        assert_eq!(parse(r#""hi""#).unwrap(), JsonValue::String("hi".to_string()));
    }

    #[test]
    fn structure() {
        let v = parse(r#"{"a": [1, 2], "b": null}"#).unwrap();
        let attendu = JsonValue::Object(vec![
            (
                "a".to_string(),
                JsonValue::Array(vec![JsonValue::Number(1.0), JsonValue::Number(2.0)]),
            ),
            ("b".to_string(), JsonValue::Null),
        ]);
        assert_eq!(v, attendu);
    }

    #[test]
    fn conteneurs_vides() {
        assert_eq!(parse("[]").unwrap(), JsonValue::Array(vec![]));
        assert_eq!(parse(" { } ").unwrap(), JsonValue::Object(vec![]));
    }

    #[test]
    fn aller_retour_compact() {
        for s in [
            r#"[1,2.5,-3]"#,
            r#"{"a":{"b":[true,false,null]},"c":"x\ny"}"#,
            r#"[[],{},[{}]]"#,
        ] {
            assert_eq!(parse(s).unwrap().to_json(), s);
        }
    }

    #[test]
    fn aller_retour_pretty() {
        let v = parse(r#"{"a":[1,{"b":"c"}],"d":[]}"#).unwrap();
        assert_eq!(parse(&v.to_json_pretty(2)).unwrap(), v);
    }

    #[test]
    fn erreurs() {
        for s in [
            "",
            "[1,]",
            r#"{"a":1,}"#,
            "[1 2]",
            r#"{"a" 1}"#,
            "{1:2}",
            "[1] x",
            "01",
            "[",
            "{",
            r#"{"a":"#,
        ] {
            assert!(parse(s).is_err(), "devrait échouer : {:?}", s);
        }
    }

    #[test]
    fn position_de_l_erreur() {
        let err = parse("[1,\n  ]").unwrap_err();
        assert_eq!((err.line, err.column), (2, 3));
    }

    #[test]
    fn profondeur() {
        let ok = format!("{}{}", "[".repeat(100), "]".repeat(100));
        assert!(parse(&ok).is_ok());

        let trop = format!("{}{}", "[".repeat(200), "]".repeat(200));
        assert!(parse(&trop).is_err());
    }

    #[test]
    fn from_str() {
        let v: JsonValue = "[1, 2]".parse().unwrap();
        assert_eq!(v.to_json(), "[1,2]");
    }
}