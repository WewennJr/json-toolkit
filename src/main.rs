use clap::{Parser, Subcommand};
use json_toolkit::diff::diff;
use json_toolkit::{parse, JsonValue};
use std::fs;
use std::io::{self, Read, Write};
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
    /// Extrait une valeur avec un chemin (ex : a.b[0].c)
    Get {
        /// Chemin à suivre : a.b[0] ou ["clé avec espace"] (mets-le entre quotes dans le shell)
        path: String,

        /// Fichier d'entrée (stdin si absent ou "-")
        file: Option<PathBuf>,

        /// Affiche les chaînes sans guillemets
        #[arg(short, long)]
        raw: bool,
    },
    /// Trie les clés de tous les objets (ordre alphabétique)
    Sort {
        /// Fichier d'entrée (stdin si absent ou "-")
        file: Option<PathBuf>,

        /// Nombre d'espaces par niveau
        #[arg(short, long, default_value_t = 2)]
        indent: usize,
    },
    /// Affiche des statistiques (nombre de valeurs par type, profondeur...)
    Stats {
        /// Fichier d'entrée (stdin si absent ou "-")
        file: Option<PathBuf>,
    },
    /// Compare deux fichiers JSON (code retour 1 s'ils diffèrent)
    Diff {
        /// Ancien fichier
        old: PathBuf,

        /// Nouveau fichier
        new: PathBuf,
    },
}

/// Codes de retour : 0 = OK, 1 = fichiers différents (`diff`), 2 = erreur.
fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli.command) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("Erreur : {message}");
            ExitCode::from(2)
        }
    }
}

fn run(command: Command) -> Result<ExitCode, String> {
    match command {
        Command::Format { file, indent } => {
            let value = load(file.as_deref())?;
            print_line(&value.to_json_pretty(indent))?;
        }
        Command::Minify { file } => {
            let value = load(file.as_deref())?;
            print_line(&value.to_json())?;
        }
        Command::Validate { file } => {
            load(file.as_deref())?;
            print_line("JSON valide")?;
        }
        Command::Get { path, file, raw } => {
            let value = load(file.as_deref())?;
            let found = value
                .query(&path)
                .map_err(|e| format!("chemin invalide : {e}"))?
                .ok_or_else(|| format!("chemin introuvable : {path}"))?;

            match found {
                JsonValue::String(s) if raw => print_line(s)?,
                other => print_line(&other.to_json_pretty(2))?,
            }
        }
        Command::Sort { file, indent } => {
            let value = load(file.as_deref())?;
            print_line(&value.sorted().to_json_pretty(indent))?;
        }
        Command::Stats { file } => {
            let value = load(file.as_deref())?;
            print_line(&value.stats().to_string())?;
        }
        Command::Diff { old, new } => {
            let a = load(Some(old.as_path()))?;
            let b = load(Some(new.as_path()))?;

            let changes = diff(&a, &b);
            for change in &changes {
                print_line(&change.to_string())?;
            }
            if !changes.is_empty() {
                return Ok(ExitCode::from(1));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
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

/// Comme `println!`, mais sans paniquer si le lecteur ferme le tuyau
/// (`jt format gros.json | head`).
fn print_line(text: &str) -> Result<(), String> {
    let mut out = io::stdout().lock();
    match writeln!(out, "{text}") {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(format!("écriture impossible : {e}")),
    }
}