//! Choix du launcher et installation de Citizen, sans connexion.
//! Utilisé par l'installateur et par le launcher (« Installer sur mon launcher »).

use crate::{config, targets, theme, Progress};
use eframe::egui::{self, Color32, RichText, Stroke};
use std::sync::{Arc, Mutex};

pub struct Chooser {
    pub targets: Vec<targets::Target>,
    pub selected: usize,
    progress: Progress,
    result: Arc<Mutex<Option<Result<String, String>>>>,
    busy: Arc<Mutex<bool>>,
}

impl Chooser {
    /// `with_citizen` : proposer aussi le Launcher Citizen dans la liste.
    pub fn new(with_citizen: bool) -> Self {
        let mut t = targets::detect();
        if !with_citizen {
            t.retain(|x| x.kind != targets::Kind::CitizenLauncher);
        }
        Self {
            selected: targets::default_choice(&t),
            targets: t,
            progress: Progress::new(),
            result: Default::default(),
            busy: Default::default(),
        }
    }

    pub fn busy(&self) -> bool {
        *self.busy.lock().unwrap()
    }

    /// `list_h` : hauteur maximale de la liste (elle défile au-delà), le bouton reste visible.
    pub fn ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, list_h: f32) {
        let busy = self.busy();
        if busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        let found = self.targets.iter().filter(|t| t.detected && t.kind != targets::Kind::CitizenLauncher).count();
        ui.label(
            RichText::new(if found > 0 {
                format!("{found} launcher{} trouvé{} sur ton PC. Pas besoin de compte pour installer.", if found > 1 { "s" } else { "" }, if found > 1 { "s" } else { "" })
            } else {
                "Aucun launcher trouvé sur ton PC. Pas besoin de compte pour installer.".to_string()
            })
            .size(15.0)
            .color(theme::MUTED),
        );
        ui.add_space(2.0);
        egui::ScrollArea::vertical().max_height(list_h).min_scrolled_height(list_h.min(300.0)).auto_shrink([false, true]).show(ui, |ui| {
        ui.add_enabled_ui(!busy, |ui| {
            for (i, t) in self.targets.iter().enumerate() {
                let sel = self.selected == i;
                let fill = if sel { Color32::from_rgba_unmultiplied(122, 31, 31, 120) } else { Color32::from_rgba_unmultiplied(30, 24, 18, 200) };
                let stroke = if sel { Stroke::new(1.5_f32, theme::GOLD) } else { Stroke::new(1.0_f32, theme::GOLD_DIM.gamma_multiply(0.6)) };
                let resp = egui::Frame::new()
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(3)
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(if sel { "◆" } else { "◇" }).color(theme::GOLD));
                            ui.label(RichText::new(&t.label).font(theme::bold_font(17.0)));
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
                        ui.label(RichText::new(&t.note).size(14.0).color(theme::MUTED));
                    })
                    .response
                    .interact(egui::Sense::click());
                if resp.clicked() {
                    self.selected = i;
                }
                ui.add_space(-2.0);
            }
        });
        });
        ui.add_space(6.0);
        let t = self.targets[self.selected].clone();
        let label = if busy { "INSTALLATION…" } else { "INSTALLER" };
        if theme::big_button(ui, label, !busy && t.support != targets::Support::None).clicked() {
            *self.busy.lock().unwrap() = true;
            *self.result.lock().unwrap() = None;
            self.progress.reset();
            let (p, res, b, c) = (self.progress.clone(), self.result.clone(), self.busy.clone(), ctx.clone());
            std::thread::spawn(move || {
                let r = targets::install(&t, &p).map_err(|e| format!("{e:#}"));
                *res.lock().unwrap() = Some(r);
                *b.lock().unwrap() = false;
                c.request_repaint();
            });
        }
        if busy {
            theme::progress(ui, &self.progress.snapshot());
        }
        match &*self.result.lock().unwrap() {
            Some(Ok(m)) => {
                ui.label(RichText::new(format!("✔ {m}")).size(15.0).color(theme::OK));
            }
            Some(Err(e)) => {
                ui.label(RichText::new(format!("⚠ {e}")).size(15.0).color(theme::ERR));
            }
            None => {}
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Le compte Citizen sert seulement pour rejoindre le serveur :").size(14.0).color(theme::MUTED));
            if ui.link(RichText::new("en créer un").size(14.0)).clicked() {
                let _ = open::that(config::REGISTER_URL);
            }
        });
    }
}
