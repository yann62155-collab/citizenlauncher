//! Écran de l'installateur : liste des launchers trouvés, installation, écran de fin.

use crate::{config, targets, theme, Progress};
use eframe::egui::{self, Color32, RichText, Stroke};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

enum State {
    Choose,
    Working,
    Done { message: String, file: Option<PathBuf>, mods: Option<PathBuf> },
    Failed(String),
}

pub struct Chooser {
    pub targets: Vec<targets::Target>,
    pub selected: usize,
    progress: Progress,
    state: Arc<Mutex<State>>,
    warn_running: bool,
}

impl Default for Chooser {
    fn default() -> Self {
        Self::new()
    }
}

impl Chooser {
    pub fn new() -> Self {
        let t = targets::detect();
        Self {
            selected: targets::default_choice(&t),
            targets: t,
            progress: Progress::new(),
            state: Arc::new(Mutex::new(State::Choose)),
            warn_running: false,
        }
    }

    fn rescan(&mut self) {
        self.targets = targets::detect();
        self.selected = targets::default_choice(&self.targets);
    }

    fn start(&mut self, ctx: &egui::Context) {
        let t = self.targets[self.selected].clone();
        if targets::is_running(&t) {
            self.warn_running = true;
            return;
        }
        self.warn_running = false;
        *self.state.lock().unwrap() = State::Working;
        self.progress.reset();
        let (p, st, c) = (self.progress.clone(), self.state.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = targets::install(&t, &p);
            *st.lock().unwrap() = match r {
                Ok(d) => State::Done { message: d.message, file: d.file, mods: d.mods_dir },
                Err(e) => State::Failed(format!("{e:#}")),
            };
            c.request_repaint();
        });
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, list_h: f32) {
        let working = matches!(*self.state.lock().unwrap(), State::Working);
        if working {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }

        // Écran de fin
        let done = match &*self.state.lock().unwrap() {
            State::Done { message, file, mods } => Some((message.clone(), file.clone(), mods.clone())),
            _ => None,
        };
        if let Some((message, file, mods)) = done {
            let t = self.targets[self.selected].clone();
            ui.vertical_centered(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("✔").size(46.0).color(theme::OK));
                ui.label(RichText::new("CITIZEN EST INSTALLÉ").font(theme::title_font(24.0)).color(theme::GOLD));
                theme::ornament(ui, 220.0);
            });
            ui.label(RichText::new(&message).size(17.0));
            if let Some(m) = &mods {
                ui.add_space(2.0);
                let jar = std::fs::read_dir(m)
                    .ok()
                    .and_then(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_string()).find(|n| n.to_lowercase().starts_with("citizenupdater")));
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("✔ {} installé dans :", jar.unwrap_or_else(|| "Citizen Updater".into()))).size(14.0).color(theme::OK));
                    ui.label(RichText::new(m.display().to_string()).size(14.0).monospace());
                });
                if theme::small_button(ui, "🗁 Ouvrir le dossier des mods").clicked() {
                    let _ = open::that(m);
                }
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new("Au premier lancement, Citizen Updater télécharge tous les mods du serveur : c'est normal que ça prenne un moment.")
                    .size(15.0)
                    .color(theme::MUTED),
            );
            ui.add_space(8.0);
            let open_label = match t.kind {
                targets::Kind::MultiMcFamily if t.exe.is_some() => "JOUER À CITIZEN".to_string(),
                targets::Kind::Official | targets::Kind::CurseForge | targets::Kind::Modrinth | targets::Kind::AtLauncher | targets::Kind::GdLauncher
                    if t.exe.is_some() || t.kind == targets::Kind::Official =>
                {
                    format!("OUVRIR {}", short_name(&t.label).to_uppercase())
                }
                _ => "OUVRIR LE DOSSIER".to_string(),
            };
            if theme::big_button(ui, &open_label, true).clicked() {
                targets::open_launcher(&t, file.as_deref());
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if theme::small_button(ui, "↺ Installer sur un autre launcher").clicked() {
                    *self.state.lock().unwrap() = State::Choose;
                    self.rescan();
                }
                if theme::small_button(ui, "🌐 citizenrp.fr").clicked() {
                    let _ = open::that(config::SITE_URL);
                }
            });
            return;
        }

        // Liste des launchers
        let found = self.targets.iter().filter(|t| t.kind != targets::Kind::OtherPack).count();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(match found {
                    0 => "Aucun launcher Minecraft trouvé sur ce PC.".to_string(),
                    1 => "1 launcher Minecraft trouvé sur ce PC.".to_string(),
                    n => format!("{n} launchers Minecraft trouvés sur ce PC."),
                })
                .size(16.0)
                .color(theme::PARCHMENT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!working, egui::Button::new(RichText::new("↻ Rechercher").size(14.0))).clicked() {
                    self.rescan();
                }
            });
        });
        egui::ScrollArea::vertical()
            .max_height(list_h)
            .min_scrolled_height(list_h.min(300.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add_enabled_ui(!working, |ui| {
                    for (i, t) in self.targets.iter().enumerate() {
                        let sel = self.selected == i;
                        let disabled = t.support == targets::Support::None;
                        let fill = if sel {
                            Color32::from_rgba_unmultiplied(122, 31, 31, 130)
                        } else {
                            Color32::from_rgba_unmultiplied(30, 24, 18, 200)
                        };
                        let stroke = if sel { Stroke::new(1.5_f32, theme::GOLD) } else { Stroke::new(1.0_f32, theme::GOLD_DIM.gamma_multiply(0.6)) };
                        let resp = egui::Frame::new()
                            .fill(fill)
                            .stroke(stroke)
                            .corner_radius(3)
                            .inner_margin(egui::Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(if sel { "◆" } else { "◇" }).color(if disabled { theme::MUTED } else { theme::GOLD }));
                                    ui.label(RichText::new(&t.label).font(theme::bold_font(17.0)).color(if disabled { theme::MUTED } else { theme::PARCHMENT }));
                                    if t.installed {
                                        ui.label(RichText::new("· déjà installé").size(13.0).color(theme::OK));
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let (txt, col) = match t.support {
                                            targets::Support::Auto => ("automatique", theme::OK),
                                            targets::Support::Import => ("import en 1 clic", theme::GOLD),
                                            targets::Support::None => ("incompatible", theme::ERR),
                                        };
                                        ui.label(RichText::new(txt).size(14.0).color(col));
                                    });
                                });
                                ui.add_space(-6.0);
                                let mut note = t.note.clone();
                                if let Some(u) = t.last_used_text() {
                                    note = format!("{note}  ({u})");
                                }
                                ui.label(RichText::new(note).size(14.0).color(theme::MUTED));
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            self.selected = i;
                            self.warn_running = false;
                        }
                        ui.add_space(-2.0);
                    }
                });
            });
        ui.add_space(6.0);

        let t = self.targets[self.selected].clone();
        if self.warn_running {
            ui.label(
                RichText::new(format!("⚠ {} est ouvert : ferme-le complètement, puis clique à nouveau sur Installer.", short_name(&t.label)))
                    .size(15.0)
                    .color(theme::ERR),
            );
        }
        let label = if working {
            "INSTALLATION…".to_string()
        } else if t.support == targets::Support::None {
            "INCOMPATIBLE".to_string()
        } else if t.installed {
            "RÉPARER / METTRE À JOUR".to_string()
        } else {
            format!("INSTALLER SUR {}", short_name(&t.label).to_uppercase())
        };
        if theme::big_button(ui, &label, !working && t.support != targets::Support::None).clicked() {
            self.start(ctx);
        }
        if working {
            theme::progress(ui, &self.progress.snapshot());
        }
        if let State::Failed(e) = &*self.state.lock().unwrap() {
            ui.label(RichText::new(format!("⚠ {e}")).size(15.0).color(theme::ERR));
        }
        ui.add_space(2.0);
        ui.label(
            RichText::new(format!(
                "Installe Minecraft {} · NeoForge {} · Citizen Updater, et ajoute le serveur à ta liste.",
                config::MC_VERSION,
                config::NEOFORGE_VERSION
            ))
            .size(13.0)
            .color(theme::MUTED),
        );
    }
}

/// « Launcher officiel Minecraft » -> « le launcher officiel », etc. (pour les boutons).
fn short_name(label: &str) -> String {
    match label {
        "Launcher officiel Minecraft" => "le launcher officiel".into(),
        l if l.starts_with("Autre launcher") => "un autre launcher".into(),
        l => l.replace(" (portable)", ""),
    }
}
