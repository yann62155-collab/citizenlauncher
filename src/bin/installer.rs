//! Installateur Citizen : détecte les launchers du PC et y installe Citizen (sans compte).
#![cfg_attr(windows, windows_subsystem = "windows")]

use citizen::{install_ui, theme};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Vec2};

struct App {
    chooser: install_ui::Chooser,
    fond: Option<egui::TextureHandle>,
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BG)).show(ctx, |ui| {
            let full = ui.max_rect();
            let painter = ui.painter().clone();
            if let Some(t) = &self.fond {
                theme::paint_cover(&painter, t, full);
            }
            theme::gradient(&painter, full, Color32::from_black_alpha(120), Color32::from_black_alpha(200));
            theme::shadow_text(&painter, Pos2::new(full.center().x, full.top() + 26.0), Align2::CENTER_TOP, "CITIZEN", theme::title_font(52.0), theme::GOLD);
            theme::shadow_text(&painter, Pos2::new(full.center().x, full.top() + 90.0), Align2::CENTER_TOP, "Installateur du royaume", theme::bold_font(20.0), theme::PARCHMENT);
            let area = Rect::from_min_max(Pos2::new(full.left() + 36.0, full.top() + 132.0), full.max - Vec2::new(36.0, 20.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
            let list_h = (area.height() - 270.0).max(160.0);
            theme::card(&mut child, |ui| {
                theme::section(ui, "Sur quel launcher installer Citizen ?");
                self.chooser.ui(ui, ctx, list_h);
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Installateur Citizen")
        .with_inner_size([620.0, 720.0])
        .with_min_inner_size([560.0, 600.0]);
    if let Some(icon) = theme::load_icon() {
        vp = vp.with_icon(icon);
    }
    eframe::run_native(
        "Installateur Citizen",
        eframe::NativeOptions { viewport: vp, ..Default::default() },
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(App { chooser: install_ui::Chooser::new(), fond: theme::background(&cc.egui_ctx) }))
        }),
    )
}
