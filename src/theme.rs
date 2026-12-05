//! Thème médiéval : noir, or ancien, rouge sombre, parchemin. Polices Cinzel + EB Garamond (OFL).

use eframe::egui::{
    self, epaint, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    RichText, Sense, Shape, Stroke, TextStyle, TextureHandle, Vec2,
};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(14, 11, 9);
pub const PANEL: Color32 = Color32::from_rgb(28, 22, 17);
pub const GOLD: Color32 = Color32::from_rgb(214, 175, 72);
pub const GOLD_DIM: Color32 = Color32::from_rgb(130, 102, 42);
pub const RED: Color32 = Color32::from_rgb(122, 31, 31);
pub const RED_LIGHT: Color32 = Color32::from_rgb(168, 44, 38);
pub const PARCHMENT: Color32 = Color32::from_rgb(236, 224, 196);
pub const MUTED: Color32 = Color32::from_rgb(170, 155, 128);
pub const OK: Color32 = Color32::from_rgb(120, 190, 100);
pub const ERR: Color32 = Color32::from_rgb(235, 115, 100);

pub fn title_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("titre".into()))
}
pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("gras".into()))
}
/// Police d'interface moderne (Inter).
pub fn ui_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("ui".into()))
}
pub fn ui_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("ui-gras".into()))
}
/// Police pochoir de THE LAST DAY (Black Ops One).
pub fn stencil_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("pochoir".into()))
}

fn install_fonts(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    f.font_data.insert("cinzel".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Cinzel-Bold.ttf"))));
    f.font_data.insert("garamond".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/EBGaramond-Regular.ttf"))));
    f.font_data.insert("garamond-gras".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/EBGaramond-SemiBold.ttf"))));
    let fallback = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "garamond".into());
    let mut titre = vec!["cinzel".to_string()];
    titre.extend(fallback.clone());
    f.families.insert(FontFamily::Name("titre".into()), titre);
    let mut gras = vec!["garamond-gras".to_string()];
    gras.extend(fallback.clone());
    f.families.insert(FontFamily::Name("gras".into()), gras);
    f.font_data.insert("inter".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf"))));
    f.font_data.insert("inter-gras".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-Bold.ttf"))));
    f.font_data.insert("pochoir".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/BlackOpsOne-Regular.ttf"))));
    for (fam, data) in [("ui", "inter"), ("ui-gras", "inter-gras"), ("pochoir", "pochoir")] {
        let mut v = vec![data.to_string()];
        v.extend(fallback.clone());
        f.families.insert(FontFamily::Name(fam.into()), v);
    }
    ctx.set_fonts(f);
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0_f32, GOLD_DIM);
    v.extreme_bg_color = Color32::from_rgb(10, 8, 6);
    v.override_text_color = Some(PARCHMENT);
    v.hyperlink_color = GOLD;
    v.selection.bg_fill = RED;
    v.selection.stroke = Stroke::new(1.0_f32, GOLD);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive] {
        w.corner_radius = CornerRadius::same(3);
    }
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(40, 31, 22);
    v.widgets.inactive.bg_fill = Color32::from_rgb(40, 31, 22);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, GOLD_DIM);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(66, 48, 28);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GOLD);
    v.widgets.active.weak_bg_fill = RED;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, GOLD_DIM);
    ctx.set_visuals(v);
    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(TextStyle::Body, FontId::proportional(17.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(17.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Heading, title_font(22.0));
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.text_edit_width = 280.0;
    ctx.set_style(style);
}

/// Charge une image PNG/JPEG en texture.
pub fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let ci = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(name, ci, egui::TextureOptions::LINEAR))
}

/// Charge l'illustration de fond (PNG intégré).
pub fn background(ctx: &egui::Context) -> Option<TextureHandle> {
    texture(ctx, "fond", include_bytes!("../assets/fond.png"))
}

/// Comme `paint_cover_tint`, avec un ancrage vertical (0 = haut de l'image, 1 = bas).
pub fn paint_cover_anchor(painter: &egui::Painter, tex: &TextureHandle, rect: Rect, tint: Color32, ay: f32) {
    let ts = tex.size_vec2();
    let scale = (rect.width() / ts.x).max(rect.height() / ts.y);
    let shown = egui::vec2(rect.width() / (ts.x * scale), rect.height() / (ts.y * scale));
    let top = (1.0 - shown.y) * ay.clamp(0.0, 1.0);
    let uv = Rect::from_min_size(Pos2::new((1.0 - shown.x) / 2.0, top), shown);
    painter.image(tex.id(), rect, uv, tint);
}

/// Peint l'image en mode « couvrir » sur `rect`, avec une teinte.
pub fn paint_cover_tint(painter: &egui::Painter, tex: &TextureHandle, rect: Rect, tint: Color32) {
    let ts = tex.size_vec2();
    let scale = (rect.width() / ts.x).max(rect.height() / ts.y);
    let shown = egui::vec2(rect.width() / (ts.x * scale), rect.height() / (ts.y * scale));
    let uv = Rect::from_center_size(Pos2::new(0.5, 0.5), shown);
    painter.image(tex.id(), rect, uv, tint);
}

/// Peint l'image en mode « couvrir » sur `rect`.
pub fn paint_cover(painter: &egui::Painter, tex: &TextureHandle, rect: Rect) {
    let ts = tex.size_vec2();
    let scale = (rect.width() / ts.x).max(rect.height() / ts.y);
    let size = ts * scale;
    let r = Rect::from_center_size(rect.center(), size);
    painter.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
}

/// Dégradé vertical.
pub fn gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut m = epaint::Mesh::default();
    m.colored_vertex(rect.left_top(), top);
    m.colored_vertex(rect.right_top(), top);
    m.colored_vertex(rect.left_bottom(), bottom);
    m.colored_vertex(rect.right_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    painter.add(Shape::mesh(m));
}

/// Dégradé horizontal.
pub fn hgradient(painter: &egui::Painter, rect: Rect, left: Color32, right: Color32) {
    let mut m = epaint::Mesh::default();
    m.colored_vertex(rect.left_top(), left);
    m.colored_vertex(rect.right_top(), right);
    m.colored_vertex(rect.left_bottom(), left);
    m.colored_vertex(rect.right_bottom(), right);
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    painter.add(Shape::mesh(m));
}

/// Texte avec ombre portée.
pub fn shadow_text(painter: &egui::Painter, pos: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32) -> Rect {
    painter.text(pos + Vec2::new(2.0, 3.0), anchor, text, font.clone(), Color32::from_black_alpha(200));
    painter.text(pos, anchor, text, font, color)
}

/// Séparateur ornemental : ──── ◆ ────
pub fn ornament(ui: &mut egui::Ui, width: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(width, 14.0), Sense::hover());
    let p = ui.painter();
    let c = r.center();
    let stroke = Stroke::new(1.0_f32, GOLD_DIM);
    p.line_segment([Pos2::new(r.left(), c.y), Pos2::new(c.x - 10.0, c.y)], stroke);
    p.line_segment([Pos2::new(c.x + 10.0, c.y), Pos2::new(r.right(), c.y)], stroke);
    p.add(Shape::convex_polygon(
        vec![c + Vec2::new(0.0, -5.0), c + Vec2::new(5.0, 0.0), c + Vec2::new(0.0, 5.0), c + Vec2::new(-5.0, 0.0)],
        GOLD,
        Stroke::NONE,
    ));
}

/// Coins dorés autour d'un cadre.
pub fn corners(painter: &egui::Painter, r: Rect, len: f32, color: Color32) {
    let s = Stroke::new(2.0_f32, color);
    for (c, dx, dy) in [
        (r.left_top(), 1.0, 1.0),
        (r.right_top(), -1.0, 1.0),
        (r.left_bottom(), 1.0, -1.0),
        (r.right_bottom(), -1.0, -1.0),
    ] {
        painter.line_segment([c, c + Vec2::new(len * dx, 0.0)], s);
        painter.line_segment([c, c + Vec2::new(0.0, len * dy)], s);
    }
}

/// Encadré sombre semi-transparent avec coins dorés.
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let resp = egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(20, 16, 12, 215))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(130, 102, 42, 160)))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    corners(ui.painter(), resp.response.rect, 10.0, GOLD);
    resp.inner
}

/// Petit titre de section en petites capitales dorées.
pub fn section(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text.to_uppercase()).font(title_font(13.0)).color(GOLD).extra_letter_spacing(1.5));
}

/// Gros bouton façon sceau de cire : dégradé rouge, double cadre doré.
pub fn big_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 64.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let hov = enabled && resp.hovered();
    let (top, bot) = if !enabled {
        (Color32::from_rgb(52, 40, 36), Color32::from_rgb(36, 28, 26))
    } else if hov {
        (Color32::from_rgb(190, 56, 44), Color32::from_rgb(110, 24, 22))
    } else {
        (RED_LIGHT, Color32::from_rgb(84, 18, 18))
    };
    gradient(p, rect, top, bot);
    let gold = if enabled { GOLD } else { GOLD_DIM };
    p.rect_stroke(rect, 2.0, Stroke::new(2.0_f32, gold), egui::StrokeKind::Inside);
    p.rect_stroke(rect.shrink(5.0), 1.0, Stroke::new(1.0_f32, gold.gamma_multiply(0.6)), egui::StrokeKind::Inside);
    for side in [-1.0f32, 1.0] {
        let c = Pos2::new(rect.center().x + side * (rect.width() / 2.0 - 22.0), rect.center().y);
        p.add(Shape::convex_polygon(
            vec![c + Vec2::new(0.0, -6.0), c + Vec2::new(6.0, 0.0), c + Vec2::new(0.0, 6.0), c + Vec2::new(-6.0, 0.0)],
            gold,
            Stroke::NONE,
        ));
    }
    let col = if enabled { PARCHMENT } else { MUTED };
    let size = match text.chars().count() {
        0..=16 => 28.0,
        17..=26 => 23.0,
        _ => 19.0,
    };
    shadow_text(p, rect.center(), Align2::CENTER_CENTER, text, title_font(size), col);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Bouton secondaire discret.
pub fn small_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).size(15.0)).fill(Color32::from_rgba_unmultiplied(40, 31, 22, 220)))
}

/// Barre de progression dorée.
pub fn progress(ui: &mut egui::Ui, p: &crate::ProgressState) {
    ui.label(RichText::new(&p.step).color(GOLD).size(15.0));
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 10.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, Color32::from_rgb(10, 8, 6));
    let f = if p.total > 0 {
        (p.done as f32 / p.total as f32).clamp(0.0, 1.0)
    } else {
        // Animation d'attente
        let t = ui.input(|i| i.time) as f32;
        (t * 0.6).fract()
    };
    let mut fill = rect;
    if p.total > 0 {
        fill.set_width(rect.width() * f);
    } else {
        fill = Rect::from_min_size(Pos2::new(rect.left() + rect.width() * f * 0.8, rect.top()), egui::vec2(rect.width() * 0.2, rect.height()));
    }
    hgradient(painter, fill, GOLD_DIM, GOLD);
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, GOLD_DIM), egui::StrokeKind::Outside);
    if p.total > 0 {
        ui.label(RichText::new(format!("{} / {}", p.done, p.total)).size(13.0).color(MUTED));
    }
}

/// Médaillon rond avec l'initiale du joueur.
pub fn medallion(ui: &mut egui::Ui, letter: &str, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::hover());
    let p = ui.painter();
    p.circle_filled(r.center(), 19.0, color);
    p.circle_stroke(r.center(), 19.0, Stroke::new(2.0_f32, GOLD));
    p.text(r.center(), Align2::CENTER_CENTER, letter, title_font(18.0), PARCHMENT);
}

pub fn load_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.rgba");
    Some(egui::IconData { rgba: bytes.to_vec(), width: 64, height: 64 })
}
