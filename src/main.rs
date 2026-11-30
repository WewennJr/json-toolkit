use clap::{Parser, Subcommand};
use json_toolkit::{parse, JsonValue};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "jt", version, about = "Boîte à outils JSON")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Indente un JSON
    Format {
        /// Fichier d'entrée (stdin si absent ou "-")
        file: Option<PathBuf>,

        /// Nombre d'espaces par niveau
        #[arg(short, long, default_value_t = 2)]
        indent: usize,
    },
    /// Supprime tous les espaces inutiles
    Minify {
        /// Fichier d'entrée (stdin si absent ou "-")
        file: Option<PathBuf>,
    },
    /// Vérifie qu'un JSON est valide
    Validate {
        /// Fichier d'entrée (stdin si absent ou "-")
        file: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("Erreur : {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Format { file, indent } => {
            let value = load(file.as_deref())?;
            println!("{}", value.to_json_pretty(indent));
        }
        Command::Minify { file } => {
            let value = load(file.as_deref())?;
            println!("{}", value.to_json());
        }
        Command::Validate { file } => {
            load(file.as_deref())?;
            println!("JSON valide");
        }
    }
    Ok(())
}

/// `None` ou "-" signifient "lire stdin" : on renvoie `None` dans les deux cas.
fn source(file: Option<&Path>) -> Option<&Path> {
    file.filter(|p| *p != Path::new("-"))
}

/// Lit l'entrée (fichier ou stdin) et la parse.
fn load(file: Option<&Path>) -> Result<JsonValue, String> {
    let (name, text) = match source(file) {
        Some(path) => {
            let text = fs::read_to_string(path)
                .map_err(|e| format!("{}: {}", path.display(), e))?;
            (path.display().to_string(), text)
        }
        None => {
            let mut buffer = String::new();
            io::stdin()
                .read_to_string(&mut buffer)
                .map_err(|e| format!("<stdin>: {e}"))?;
            ("<stdin>".to_string(), buffer)
        }
    };

    parse(&text).map_err(|e| format!("{name}: {e}"))
}