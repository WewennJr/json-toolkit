use json_toolkit::JsonValue;

fn main() {
    let v = JsonValue::Object(vec![
        ("nom".to_string(), JsonValue::String("Ewenn".to_string())),
        ("age".to_string(), JsonValue::Number(20.0)),
        (
            "tags".to_string(),
            JsonValue::Array(vec![JsonValue::Bool(true), JsonValue::Null]),
        ),
    ]);

    println!("{}", v.to_json());
    println!("{}", v.to_json_pretty(2));
}