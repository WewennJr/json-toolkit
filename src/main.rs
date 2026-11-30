use json_toolkit::parse;

fn main() {
    let entrees = [
        r#"{"nom": "Ewenn", "tags": ["rust", "json"], "age": 20}"#,
        "[1, 2,\n  ]",
    ];

    for input in entrees {
        match parse(input) {
            Ok(v) => println!("{}\n", v.to_json_pretty(2)),
            Err(e) => eprintln!("Erreur : {}\n", e),
        }
    }
}