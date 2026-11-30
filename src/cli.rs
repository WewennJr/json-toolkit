use std::io::Write;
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