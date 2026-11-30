use json_toolkit::lexer::tokenize;

fn main() {
    let input = r#"{"nom": "Ewenn", "age": 20, "ok": true}"#;

    match tokenize(input) {
        Ok(tokens) => {
            for t in tokens {
                println!("{}:{}  {:?}", t.line, t.column, t.token);
            }
        }
        Err(e) => eprintln!("Erreur : {}", e),
    }
}