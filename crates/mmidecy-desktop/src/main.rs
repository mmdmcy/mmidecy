use eframe::egui;
use mmidecy_core::csv_preview::{CsvCellKind, CsvPreviewOptions, preview_csv};
use mmidecy_core::json_tools::{format_json, validate_json};
use mmidecy_core::package_safety::inspect_manifest;
use mmidecy_core::runners::{RunCommand, resolve_run_command};
use mmidecy_core::workspace::{WorkspaceFile, collect_workspace_files};
use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1240.0, 780.0]),
        ..Default::default()
    };

    eframe::run_native(
        "mmidecy",
        options,
        Box::new(|cc| Ok(Box::new(MmidecyApp::new(cc)))),
    )
}

struct MmidecyApp {
    project_root: Option<PathBuf>,
    files: Vec<WorkspaceFile>,
    active_file: Option<PathBuf>,
    active_display_path: String,
    editor_text: String,
    dirty: bool,
    terminal_open: bool,
    terminal_input: String,
    terminal_output: String,
    run_output: String,
    status: String,
}

impl MmidecyApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Self {
            project_root: None,
            files: Vec::new(),
            active_file: None,
            active_display_path: "No file open".to_string(),
            editor_text: String::new(),
            dirty: false,
            terminal_open: false,
            terminal_input: String::new(),
            terminal_output: String::new(),
            run_output: String::new(),
            status: "Open a folder to start.".to_string(),
        }
    }

    fn open_folder_dialog(&mut self) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.open_folder(folder);
        }
    }

    fn open_folder(&mut self, folder: PathBuf) {
        self.project_root = Some(folder);
        self.refresh_files();
        self.active_file = None;
        self.active_display_path = "No file open".to_string();
        self.editor_text.clear();
        self.dirty = false;
        self.status = format!("Loaded {} files.", self.files.len());
    }

    fn refresh_files(&mut self) {
        if let Some(root) = &self.project_root {
            self.files = collect_workspace_files(root, 2_000);
        }
    }

    fn open_file(&mut self, file: PathBuf, display_path: String) {
        match fs::read_to_string(&file) {
            Ok(content) => {
                self.active_file = Some(file);
                self.active_display_path = display_path;
                self.editor_text = content;
                self.dirty = false;
                self.status = "File loaded.".to_string();
            }
            Err(error) => {
                self.status = format!("Could not open file: {error}");
            }
        }
    }

    fn save_active_file(&mut self) -> bool {
        let Some(file) = &self.active_file else {
            self.status = "No file is open.".to_string();
            return false;
        };

        match fs::write(file, &self.editor_text) {
            Ok(()) => {
                self.dirty = false;
                self.status = "Saved.".to_string();
                true
            }
            Err(error) => {
                self.status = format!("Save failed: {error}");
                false
            }
        }
    }

    fn run_active_file(&mut self) {
        if self.dirty && !self.save_active_file() {
            return;
        }

        let Some(file) = &self.active_file else {
            self.status = "Open a file before running.".to_string();
            return;
        };
        let Some(root) = &self.project_root else {
            self.status = "Open a folder before running.".to_string();
            return;
        };

        let resolution = resolve_run_command(file, root);
        if let Some(command) = resolution.command {
            self.status = format!("Running {}...", command.label);
            self.run_output = execute_command(&command);
            self.status = format!("Finished {}.", command.label);
        } else {
            let language = resolution.language.unwrap_or_else(|| "file".to_string());
            let missing = if resolution.missing_tools.is_empty() {
                "No matching runner found.".to_string()
            } else {
                format!(
                    "Missing local tool(s): {}",
                    resolution.missing_tools.join(", ")
                )
            };
            self.run_output = format!("{language}: {missing}\n{}", resolution.notes.join("\n"));
            self.status = "Run recipe unavailable.".to_string();
        }
    }

    fn run_terminal_command(&mut self) {
        let command = self.terminal_input.trim().to_string();
        if command.is_empty() {
            return;
        }

        let working_dir = self
            .project_root
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let run_command = shell_command(command.clone(), working_dir);
        self.terminal_output
            .push_str(&format!("$ {command}\n{}\n", execute_command(&run_command)));
        self.terminal_input.clear();
    }

    fn format_json_file(&mut self) {
        match format_json(&self.editor_text) {
            Ok(formatted) => {
                self.editor_text = formatted;
                self.dirty = true;
                self.status = "JSON formatted.".to_string();
            }
            Err(error) => {
                self.status = error.to_string();
            }
        }
    }

    fn active_extension(&self) -> Option<String> {
        self.active_file
            .as_ref()
            .and_then(|path| path.extension())
            .and_then(OsStr::to_str)
            .map(str::to_ascii_lowercase)
    }
}

impl eframe::App for MmidecyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);

        egui::Panel::top("top_bar").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Open Folder").clicked() {
                    self.open_folder_dialog();
                }
                if ui
                    .add_enabled(
                        self.active_file.is_some() && self.dirty,
                        egui::Button::new("Save"),
                    )
                    .clicked()
                {
                    self.save_active_file();
                }
                if ui
                    .add_enabled(self.active_file.is_some(), egui::Button::new("Run"))
                    .clicked()
                {
                    self.run_active_file();
                }
                if ui.button("Terminal").clicked() {
                    self.terminal_open = !self.terminal_open;
                }
                if ui.button("Refresh").clicked() {
                    self.refresh_files();
                }
                ui.separator();
                ui.label(if self.dirty {
                    format!("{} *", self.active_display_path)
                } else {
                    self.active_display_path.clone()
                });
            });
        });

        egui::Panel::bottom("status_bar").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.separator();
                ui.label("Run: Ctrl/Cmd+Enter");
                ui.separator();
                ui.label("Terminal: Ctrl/Cmd+Shift+T");
            });
        });

        egui::Panel::left("file_tree")
            .resizable(true)
            .default_size(260.0)
            .show_inside(ui, |ui| {
                ui.heading("Files");
                ui.separator();
                let files = self.files.clone();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for file in files {
                        let selected = self.active_file.as_ref() == Some(&file.path);
                        if ui
                            .selectable_label(selected, file.display_path.clone())
                            .clicked()
                        {
                            self.open_file(file.path, file.display_path);
                        }
                    }
                });
            });

        egui::Panel::right("inspector")
            .resizable(true)
            .default_size(320.0)
            .show_inside(ui, |ui| {
                ui.heading("Overview");
                ui.separator();
                self.render_inspector(ui);
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let response = egui::TextEdit::multiline(&mut self.editor_text)
                .code_editor()
                .desired_width(f32::INFINITY)
                .desired_rows(32)
                .lock_focus(true)
                .show(ui);
            if response.response.changed() {
                self.dirty = true;
            }
        });

        if self.terminal_open {
            egui::Panel::bottom("terminal")
                .resizable(true)
                .default_size(220.0)
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Terminal");
                        if ui.button("Clear").clicked() {
                            self.terminal_output.clear();
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.terminal_output)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(7)
                                    .interactive(false),
                            );
                        });
                    ui.horizontal(|ui| {
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut self.terminal_input)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                        if response.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter))
                        {
                            self.run_terminal_command();
                        }
                        if ui.button("Run").clicked() {
                            self.run_terminal_command();
                        }
                    });
                });
        }
    }
}

impl MmidecyApp {
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::Enter)) {
            self.run_active_file();
        }
        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::S)) {
            self.save_active_file();
        }
        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::O)) {
            self.open_folder_dialog();
        }
        if ctx.input(|input| {
            input.modifiers.command && input.modifiers.shift && input.key_pressed(egui::Key::T)
        }) {
            self.terminal_open = !self.terminal_open;
        }
    }

    fn render_inspector(&mut self, ui: &mut egui::Ui) {
        if ui.button("Run Active File").clicked() {
            self.run_active_file();
        }
        if !self.run_output.is_empty() {
            ui.collapsing("Run Output", |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.run_output)
                        .font(egui::TextStyle::Monospace)
                        .desired_width(f32::INFINITY)
                        .desired_rows(8)
                        .interactive(false),
                );
            });
        }

        ui.separator();
        match self.active_extension().as_deref() {
            Some("json") => self.render_json_tools(ui),
            Some("ipynb") => self.render_notebook_preview(ui),
            Some("csv") | Some("tsv") => self.render_csv_preview(ui),
            _ => {
                ui.label("Open JSON, CSV, package, or notebook files for focused tools.");
            }
        }

        if let Some(file) = &self.active_file {
            if let Some(overview) = inspect_manifest(file, &self.editor_text) {
                ui.separator();
                ui.heading("Package Safety");
                ui.label("Policy: upgrades must be at least 14 days old.");
                ui.label(format!("Manifest hash: {}", overview.content_sha256));
                for warning in overview.warnings {
                    ui.colored_label(egui::Color32::YELLOW, warning);
                }
                egui::ScrollArea::vertical()
                    .max_height(180.0)
                    .show(ui, |ui| {
                        for dependency in overview.dependencies {
                            let color = if dependency.pinned {
                                egui::Color32::LIGHT_GREEN
                            } else {
                                egui::Color32::YELLOW
                            };
                            ui.colored_label(
                                color,
                                format!(
                                    "{} {} ({})",
                                    dependency.name, dependency.requirement, dependency.group
                                ),
                            );
                        }
                    });
            }
        }
    }

    fn render_json_tools(&mut self, ui: &mut egui::Ui) {
        ui.heading("JSON");
        ui.horizontal(|ui| {
            if ui.button("Validate").clicked() {
                let report = validate_json(&self.editor_text);
                self.status = if report.valid {
                    "JSON is valid.".to_string()
                } else {
                    report
                        .error
                        .unwrap_or_else(|| "JSON is invalid.".to_string())
                };
            }
            if ui.button("Format").clicked() {
                self.format_json_file();
            }
        });
    }

    fn render_csv_preview(&mut self, ui: &mut egui::Ui) {
        ui.heading("CSV Preview");
        let preview = preview_csv(&self.editor_text, CsvPreviewOptions::default());
        ui.label(format!("Delimiter: {:?}", preview.delimiter));
        if preview.truncated_rows || preview.truncated_columns {
            ui.colored_label(egui::Color32::YELLOW, "Large file preview is truncated.");
        }

        egui::ScrollArea::both().max_height(300.0).show(ui, |ui| {
            egui::Grid::new("csv_grid").striped(true).show(ui, |ui| {
                for header in &preview.headers {
                    ui.strong(header);
                }
                ui.end_row();
                for row in preview.rows.iter().take(80) {
                    for cell in row {
                        let color = match cell.kind {
                            CsvCellKind::Integer | CsvCellKind::Float => egui::Color32::LIGHT_BLUE,
                            CsvCellKind::Boolean => egui::Color32::LIGHT_GREEN,
                            CsvCellKind::DateLike => egui::Color32::GOLD,
                            CsvCellKind::Empty => egui::Color32::GRAY,
                            CsvCellKind::Text => ui.visuals().text_color(),
                        };
                        ui.colored_label(color, &cell.value);
                    }
                    ui.end_row();
                }
            });
        });
    }

    fn render_notebook_preview(&mut self, ui: &mut egui::Ui) {
        ui.heading("Notebook");
        let report = validate_json(&self.editor_text);
        if !report.valid {
            ui.colored_label(
                egui::Color32::YELLOW,
                report
                    .error
                    .unwrap_or_else(|| "Notebook JSON is invalid.".to_string()),
            );
            return;
        }

        let Ok(value) = serde_json::from_str::<serde_json::Value>(&self.editor_text) else {
            return;
        };
        let cells = value
            .get("cells")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        ui.label(format!("Cells: {}", cells.len()));
        for (index, cell) in cells.iter().take(12).enumerate() {
            let cell_type = cell
                .get("cell_type")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("unknown");
            let source = cell
                .get("source")
                .and_then(serde_json::Value::as_array)
                .map(|source| {
                    source
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .collect::<String>()
                })
                .unwrap_or_default();
            ui.collapsing(format!("{}: {}", index + 1, cell_type), |ui| {
                ui.monospace(source);
            });
        }
    }
}

fn execute_command(command: &RunCommand) -> String {
    match Command::new(&command.program)
        .args(&command.args)
        .current_dir(&command.working_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(output) => {
            let mut text = String::new();
            text.push_str(&format!(
                "> {} {}\n\n",
                command.program,
                command.args.join(" ")
            ));
            text.push_str(&String::from_utf8_lossy(&output.stdout));
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            text.push_str(&format!("\nexit: {}\n", output.status));
            text
        }
        Err(error) => format!("Could not execute {}: {error}", command.program),
    }
}

fn shell_command(command_line: String, working_dir: PathBuf) -> RunCommand {
    if cfg!(windows) {
        RunCommand {
            label: "terminal".to_string(),
            program: "cmd".to_string(),
            args: vec!["/C".to_string(), command_line],
            working_dir,
        }
    } else {
        RunCommand {
            label: "terminal".to_string(),
            program: "sh".to_string(),
            args: vec!["-lc".to_string(), command_line],
            working_dir,
        }
    }
}
