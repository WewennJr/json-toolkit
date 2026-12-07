use eframe::egui;
use json_toolkit::path::format_path;
use json_toolkit::{parse, JsonError, JsonValue, Segment};
use std::fs;

/// Nombre max d'enfants affichés par nœud dans l'arbre (sinon un tableau de
/// 200 000 éléments gèlerait l'interface).
const MAX_CHILDREN: usize = 200;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 700.0]),
        ..Default::default()
    };

    eframe::run_native(
        "jt : boîte à outils JSON",
        options,
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )
}

// ---------------------------------------------------------------------------
// Logique de l'appli (aucun dessin ici : c'est ce qui la rend testable)
// ---------------------------------------------------------------------------

#[derive(Default, Debug, PartialEq)]
enum QueryResult {
    #[default]
    None,
    NoJson,
    BadPath(String),
    NotFound,
    Found(String),
}

#[derive(Default)]
struct Model {
    input: String,
    output: String,
    /// `Some` si l'entrée est un JSON valide.
    parsed: Option<JsonValue>,
    /// `Some` si l'entrée n'est pas vide mais invalide.
    error: Option<JsonError>,
    file_path: String,
    indent: usize,
    path_query: String,
    query_result: QueryResult,
    /// Dernier message d'action (erreur de fichier, entrée invalide...).
    message: Option<String>,
}

impl Model {
    fn new() -> Self {
        Model {
            indent: 2,
            ..Default::default()
        }
    }

    /// À appeler dès que `input` change.
    fn reparse(&mut self) {
        self.message = None;

        if self.input.trim().is_empty() {
            self.parsed = None;
            self.error = None;
        } else {
            match parse(&self.input) {
                Ok(value) => {
                    self.parsed = Some(value);
                    self.error = None;
                }
                Err(e) => {
                    self.parsed = None;
                    self.error = Some(e);
                }
            }
        }
        self.refresh_query();
    }

    fn set_input(&mut self, text: String) {
        self.input = text;
        self.reparse();
    }

    /// À appeler quand `path_query` ou `parsed` change.
    fn refresh_query(&mut self) {
        self.query_result = if self.path_query.is_empty() {
            QueryResult::None
        } else {
            match &self.parsed {
                None => QueryResult::NoJson,
                Some(value) => match value.query(&self.path_query) {
                    Err(e) => QueryResult::BadPath(e.to_string()),
                    Ok(None) => QueryResult::NotFound,
                    Ok(Some(found)) => QueryResult::Found(found.to_json_pretty(self.indent)),
                },
            }
        };
    }

    fn set_path(&mut self, path: String) {
        self.path_query = path;
        self.refresh_query();
    }

    /// Applique une opération à la valeur parsée et met le résultat dans `output`.
    fn run(&mut self, operation: impl FnOnce(&JsonValue, usize) -> String) -> bool {
        match &self.parsed {
            Some(value) => {
                self.output = operation(value, self.indent);
                self.message = None;
                true
            }
            None => {
                self.message = Some("Rien à traiter : l'entrée n'est pas un JSON valide".into());
                false
            }
        }
    }

    fn format(&mut self) -> bool {
        self.run(|v, indent| v.to_json_pretty(indent))
    }

    fn minify(&mut self) -> bool {
        self.run(|v, _| v.to_json())
    }

    fn sort(&mut self) -> bool {
        self.run(|v, indent| v.sorted().to_json_pretty(indent))
    }

    fn stats(&mut self) -> bool {
        self.run(|v, _| v.stats().to_string())
    }

    /// Remplace l'entrée par la sortie (pour enchaîner les opérations).
    fn output_to_input(&mut self) {
        let text = self.output.clone();
        self.set_input(text);
    }

    fn open_file(&mut self) {
        match fs::read_to_string(&self.file_path) {
            Ok(text) => self.set_input(text),
            Err(e) => self.message = Some(format!("{} : {e}", self.file_path)),
        }
    }

    fn save_output(&mut self) {
        if self.file_path.is_empty() {
            self.message = Some("Indique d'abord un chemin de fichier".into());
        } else if self.output.is_empty() {
            self.message = Some("Rien à enregistrer : la sortie est vide".into());
        } else {
            self.message = Some(match fs::write(&self.file_path, &self.output) {
                Ok(()) => format!("Enregistré dans {}", self.file_path),
                Err(e) => format!("{} : {e}", self.file_path),
            });
        }
    }
}

// ---------------------------------------------------------------------------
// Interface
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Output,
    Tree,
}

struct App {
    model: Model,
    tab: Tab,
}

impl Default for App {
    fn default() -> Self {
        App {
            model: Model::new(),
            tab: Tab::Output,
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Fichier glissé-déposé sur la fenêtre.
        let dropped = ui.ctx().input(|i| i.raw.dropped_files.clone());
        if let Some(file) = dropped.first() {
            self.model.file_path = file.path().display().to_string();
            self.model.open_file();
        }

        egui::Panel::top("barre_outils").show(ui, |ui| {
            self.toolbar(ui);
        });

        egui::Panel::bottom("statut").show(ui, |ui| {
            self.status_bar(ui);
        });

        egui::Panel::left("entree")
            .resizable(true)
            .default_size(480.0)
            .show(ui, |ui| {
                self.input_pane(ui);
            });

        egui::CentralPanel::default().show(ui, |ui| {
            self.right_pane(ui);
        });
    }
}

impl App {
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Fichier");
            ui.add(
                egui::TextEdit::singleline(&mut self.model.file_path)
                    .desired_width(280.0)
                    .hint_text("chemin, ou glisse un fichier ici"),
            );
            if ui.button("Ouvrir").clicked() {
                self.model.open_file();
            }
            if ui.button("Enregistrer la sortie").clicked() {
                self.model.save_output();
            }

            ui.separator();

            let mut produced = false;
            if ui.button("Formater").clicked() {
                produced = self.model.format();
            }
            if ui.button("Minifier").clicked() {
                produced = self.model.minify();
            }
            if ui.button("Trier les clés").clicked() {
                produced = self.model.sort();
            }
            if ui.button("Stats").clicked() {
                produced = self.model.stats();
            }
            if produced {
                self.tab = Tab::Output;
            }

            ui.separator();

            ui.label("Indentation");
            let before = self.model.indent;
            ui.add(egui::DragValue::new(&mut self.model.indent).range(0..=8));
            if self.model.indent != before {
                self.model.refresh_query();
            }
        });
        ui.add_space(4.0);
    }

    fn input_pane(&mut self, ui: &mut egui::Ui) {
        ui.heading("Entrée");

        let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
        let rows = ((ui.available_height() / row_height) as usize).max(10);

        egui::ScrollArea::vertical().show(ui, |ui| {
            let response = ui.add(
                egui::TextEdit::multiline(&mut self.model.input)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows)
                    .hint_text("Colle ton JSON ici..."),
            );
            if response.changed() {
                self.model.reparse();
            }
        });
    }

    fn right_pane(&mut self, ui: &mut egui::Ui) {
        // Barre de chemin.
        ui.horizontal(|ui| {
            ui.label("Chemin");
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.model.path_query)
                    .desired_width(300.0)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("a.b[0].c"),
            );
            if response.changed() {
                self.model.refresh_query();
            }
        });

        match &self.model.query_result {
            QueryResult::None => {}
            QueryResult::NoJson => {
                ui.colored_label(egui::Color32::GRAY, "L'entrée n'est pas un JSON valide");
            }
            QueryResult::BadPath(message) => {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("Chemin invalide : {message}"));
            }
            QueryResult::NotFound => {
                ui.colored_label(egui::Color32::LIGHT_RED, "Chemin introuvable");
            }
            QueryResult::Found(text) => {
                egui::ScrollArea::vertical()
                    .id_salt("resultat_chemin")
                    .max_height(140.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut text.as_str())
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        );
                    });
            }
        }

        ui.separator();

        // Onglets.
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Output, "Sortie");
            ui.selectable_value(&mut self.tab, Tab::Tree, "Arbre");
        });
        ui.separator();

        match self.tab {
            Tab::Output => self.output_tab(ui),
            Tab::Tree => self.tree_tab(ui),
        }
    }

    fn output_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Copier").clicked() {
                ui.ctx().copy_text(self.model.output.clone());
            }
            if ui.button("Utiliser comme entrée").clicked() {
                self.model.output_to_input();
            }
        });

        let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
        let rows = ((ui.available_height() / row_height) as usize).max(5);

        egui::ScrollArea::vertical()
            .id_salt("sortie")
            .show(ui, |ui| {
                // `&mut &str` : un TextEdit en lecture seule (sélectionnable, copiable).
                ui.add(
                    egui::TextEdit::multiline(&mut self.model.output.as_str())
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(rows),
                );
            });
    }

    fn tree_tab(&mut self, ui: &mut egui::Ui) {
        let mut clicked: Option<String> = None;

        egui::ScrollArea::both().id_salt("arbre").show(ui, |ui| match &self.model.parsed {
            Some(value) => {
                let mut path = Vec::new();
                show_tree(ui, "racine", value, &mut path, &mut clicked);
            }
            None => {
                ui.label("Rien à afficher : l'entrée est vide ou invalide.");
            }
        });

        // L'emprunt de `self.model.parsed` est terminé : on peut modifier le modèle.
        if let Some(path) = clicked {
            self.model.set_path(path);
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            match (&self.model.parsed, &self.model.error) {
                (Some(value), _) => {
                    let total = value.stats().total();
                    ui.colored_label(
                        egui::Color32::LIGHT_GREEN,
                        format!("JSON valide ({total} valeurs)"),
                    );
                }
                (None, Some(error)) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, error.to_string());
                }
                (None, None) => {
                    ui.colored_label(egui::Color32::GRAY, "Entrée vide");
                }
            }

            if let Some(message) = &self.model.message {
                ui.separator();
                ui.label(message);
            }
        });
        ui.add_space(2.0);
    }
}

// ---------------------------------------------------------------------------
// Arbre
// ---------------------------------------------------------------------------

/// Affiche récursivement `value`. `path` est le chemin du nœud courant ;
/// si l'utilisateur clique, on écrit ce chemin dans `clicked`.
fn show_tree(
    ui: &mut egui::Ui,
    label: &str,
    value: &JsonValue,
    path: &mut Vec<Segment>,
    clicked: &mut Option<String>,
) {
    match value {
        JsonValue::Object(fields) => {
            let title = format!("{label}  {{ {} }}", fields.len());
            let response = egui::CollapsingHeader::new(title)
                .id_salt(format_path(path))
                .default_open(path.len() < 2)
                .show(ui, |ui| {
                    for (key, child) in fields.iter().take(MAX_CHILDREN) {
                        path.push(Segment::Key(key.clone()));
                        show_tree(ui, key, child, path, clicked);
                        path.pop();
                    }
                    show_remaining(ui, fields.len());
                });
            if response.header_response.clicked() {
                *clicked = Some(format_path(path));
            }
        }
        JsonValue::Array(items) => {
            let title = format!("{label}  [ {} ]", items.len());
            let response = egui::CollapsingHeader::new(title)
                .id_salt(format_path(path))
                .default_open(path.len() < 2)
                .show(ui, |ui| {
                    for (i, child) in items.iter().take(MAX_CHILDREN).enumerate() {
                        path.push(Segment::Index(i));
                        show_tree(ui, &format!("[{i}]"), child, path, clicked);
                        path.pop();
                    }
                    show_remaining(ui, items.len());
                });
            if response.header_response.clicked() {
                *clicked = Some(format_path(path));
            }
        }
        scalar => {
            let text = format!("{label} : {}", shorten(&scalar.to_json(), 100));
            let colored = egui::RichText::new(text).color(scalar_color(scalar));
            if ui.selectable_label(false, colored).clicked() {
                *clicked = Some(format_path(path));
            }
        }
    }
}

fn show_remaining(ui: &mut egui::Ui, total: usize) {
    if total > MAX_CHILDREN {
        ui.weak(format!("... et {} autres", total - MAX_CHILDREN));
    }
}

fn scalar_color(value: &JsonValue) -> egui::Color32 {
    match value {
        JsonValue::String(_) => egui::Color32::from_rgb(110, 180, 100),
        JsonValue::Number(_) => egui::Color32::from_rgb(220, 150, 70),
        _ => egui::Color32::from_rgb(100, 160, 230),
    }
}

/// Tronque à `max` caractères (et pas octets : attention aux accents).
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let cut: String = text.chars().take(max).collect();
        format!("{cut}...")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model_with(input: &str) -> Model {
        let mut m = Model::new();
        m.set_input(input.to_string());
        m
    }

    #[test]
    fn entree_valide_invalide_vide() {
        let m = model_with(r#"{"a": 1}"#);
        assert!(m.parsed.is_some() && m.error.is_none());

        let m = model_with("[1,");
        assert!(m.parsed.is_none() && m.error.is_some());

        let m = model_with("   \n ");
        assert!(m.parsed.is_none() && m.error.is_none());
    }

    #[test]
    fn operations() {
        let mut m = model_with(r#"{"b": 1, "a": [2]}"#);

        assert!(m.minify());
        assert_eq!(m.output, r#"{"b":1,"a":[2]}"#);

        assert!(m.sort());
        assert_eq!(m.output, "{\n  \"a\": [\n    2\n  ],\n  \"b\": 1\n}");

        m.indent = 4;
        assert!(m.format());
        assert!(m.output.starts_with("{\n    \"b\": 1"));

        assert!(m.stats());
        assert!(m.output.contains("profondeur max : 2"));
    }

    #[test]
    fn operation_sur_entree_invalide() {
        let mut m = model_with("[1,");
        m.output = "ancienne sortie".into();
        assert!(!m.format());
        assert!(m.message.is_some());
        assert_eq!(m.output, "ancienne sortie"); // la sortie n'est pas écrasée
    }

    #[test]
    fn chemin() {
        let mut m = model_with(r#"{"a": [10, {"b": "x"}]}"#);

        m.set_path("a[1].b".into());
        assert_eq!(m.query_result, QueryResult::Found("\"x\"".into()));

        m.set_path("a[9]".into());
        assert_eq!(m.query_result, QueryResult::NotFound);

        m.set_path("a[".into());
        assert!(matches!(m.query_result, QueryResult::BadPath(_)));

        m.set_path(String::new());
        assert_eq!(m.query_result, QueryResult::None);

        // Le résultat se met à jour quand l'entrée change.
        m.set_path("a[0]".into());
        m.set_input(r#"{"a": [11]}"#.into());
        assert_eq!(m.query_result, QueryResult::Found("11".into()));
        m.set_input("[".into());
        assert_eq!(m.query_result, QueryResult::NoJson);
    }

    #[test]
    fn sortie_vers_entree() {
        let mut m = model_with(r#"{"a":1}"#);
        m.format();
        m.output_to_input();
        assert_eq!(m.input, "{\n  \"a\": 1\n}");
        assert!(m.parsed.is_some());
    }

    #[test]
    fn fichiers() {
        let mut m = Model::new();

        m.file_path = "/chemin/qui/n/existe/pas.json".into();
        m.open_file();
        assert!(m.message.is_some());

        let path = std::env::temp_dir().join("jt_gui_test.json");
        m.file_path = path.display().to_string();
        m.set_input(r#"[1, 2]"#.into());
        m.minify();
        m.save_output();
        assert_eq!(fs::read_to_string(&path).unwrap(), "[1,2]");

        let mut m2 = Model::new();
        m2.file_path = path.display().to_string();
        m2.open_file();
        assert_eq!(m2.input, "[1,2]");
        assert!(m2.parsed.is_some());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn tronquer() {
        assert_eq!(shorten("abc", 5), "abc");
        assert_eq!(shorten("ééééé", 3), "ééé...");
    }
}