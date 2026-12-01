use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// Lance le binaire `jt` avec ces arguments, en lui envoyant `stdin`.
fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_jt"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();

    child.wait_with_output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// Écrit un fichier temporaire (dans le dossier prévu par Cargo pour les tests).
fn temp_file(name: &str, content: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, content).unwrap();
    path
}

#[test]
fn minify() {
    let out = run(&["minify"], r#"{ "a" : [ 1 , 2 ] }"#);
    assert!(out.status.success());
    assert_eq!(stdout(&out), "{\"a\":[1,2]}\n");
}

#[test]
fn format_indent_par_defaut() {
    let out = run(&["format"], "[1]");
    assert!(out.status.success());
    assert_eq!(stdout(&out), "[\n  1\n]\n");
}

#[test]
fn format_indent_4() {
    let out = run(&["format", "--indent", "4"], "[1]");
    assert_eq!(stdout(&out), "[\n    1\n]\n");
}

#[test]
fn validate_ok() {
    let out = run(&["validate"], r#"{"a": true}"#);
    assert!(out.status.success());
    assert_eq!(stdout(&out), "JSON valide\n");
}

#[test]
fn validate_erreur() {
    let out = run(&["validate"], "[1,]");
    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(err.contains("<stdin>"), "stderr = {err}");
    assert!(err.contains("ligne 1, colonne 4"), "stderr = {err}");
}

#[test]
fn fichier_inexistant() {
    let out = run(&["validate", "/chemin/qui/n/existe/pas.json"], "");
    assert!(!out.status.success());
}

#[test]
fn get_valeur() {
    let json = r#"{"a": {"b": [10, {"c": "ok"}]}}"#;

    let out = run(&["get", "a.b[0]"], json);
    assert!(out.status.success());
    assert_eq!(stdout(&out), "10\n");

    let out = run(&["get", "a.b[1]"], json);
    assert_eq!(stdout(&out), "{\n  \"c\": \"ok\"\n}\n");
}

#[test]
fn get_raw() {
    let json = r#"{"nom": "Ewenn"}"#;
    assert_eq!(stdout(&run(&["get", "nom"], json)), "\"Ewenn\"\n");
    assert_eq!(stdout(&run(&["get", "nom", "--raw"], json)), "Ewenn\n");
}

#[test]
fn get_introuvable_et_invalide() {
    let out = run(&["get", "x.y"], r#"{"a": 1}"#);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("chemin introuvable"));

    let out = run(&["get", "a["], r#"{"a": 1}"#);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("chemin invalide"));
}

#[test]
fn sort() {
    let out = run(&["sort", "--indent", "1"], r#"{"b": 1, "a": {"z": 0, "y": 0}}"#);
    assert!(out.status.success());
    assert_eq!(
        stdout(&out),
        "{\n \"a\": {\n  \"y\": 0,\n  \"z\": 0\n },\n \"b\": 1\n}\n"
    );
}

#[test]
fn stats() {
    let out = run(&["stats"], r#"{"a": [1, "x", null], "b": true}"#);
    assert!(out.status.success());
    let texte = stdout(&out);
    assert!(texte.contains("valeurs        : 6"), "{texte}");
    assert!(texte.contains("profondeur max : 2"), "{texte}");
}

#[test]
fn diff_identiques() {
    let a = temp_file("diff_id_a.json", r#"{"a": 1, "b": 2}"#);
    let b = temp_file("diff_id_b.json", r#"{"b": 2, "a": 1}"#);
    let out = run(&["diff", a.to_str().unwrap(), b.to_str().unwrap()], "");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), "");
}

#[test]
fn diff_differents() {
    let a = temp_file("diff_ne_a.json", r#"{"a": 1, "b": [1, 2]}"#);
    let b = temp_file("diff_ne_b.json", r#"{"a": 2, "b": [1]}"#);
    let out = run(&["diff", a.to_str().unwrap(), b.to_str().unwrap()], "");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout(&out), "~ a: 1 -> 2\n- b[1]: 2\n");
}

#[test]
fn diff_fichier_invalide() {
    let a = temp_file("diff_bad_a.json", "[1,");
    let b = temp_file("diff_bad_b.json", "[1]");
    let out = run(&["diff", a.to_str().unwrap(), b.to_str().unwrap()], "");
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("diff_bad_a.json"));
}