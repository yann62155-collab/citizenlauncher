//! Citizen Launcher : deux univers (CITIZEN et THE LAST DAY), chacun dans sa propre instance.
//! La connexion Microsoft est gérée par le moteur de jeu intégré, déjà
//! approuvé par Mojang : aucune application Azure n'est nécessaire.
#![cfg_attr(windows, windows_subsystem = "windows")]

use citizen::{config, install_ui, instance, prism, remote, selfupdate, status, sync, theme, Progress};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

const SIDEBAR_W: f32 = 236.0;
const BG_DARK: Color32 = Color32::from_rgb(13, 15, 20);
const SIDEBAR: Color32 = Color32::from_rgb(17, 19, 26);
const CARD: Color32 = Color32::from_rgb(22, 25, 33);
const LINE: Color32 = Color32::from_rgb(44, 48, 60);
const TEXT: Color32 = Color32::from_rgb(232, 234, 240);
const DIM: Color32 = Color32::from_rgb(150, 156, 170);
const GREEN: Color32 = Color32::from_rgb(76, 190, 110);
const LINK: Color32 = Color32::from_rgb(110, 160, 255);

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Servers,
    News,
    Profile,
    Settings,
}

#[derive(Clone)]
enum Job {
    Play,
    Verify,
    Repair { clean: bool },
    Rollback,
}

/// Informations de fond par serveur (version disponible, fichiers en trop…).
#[derive(Clone, Default)]
struct Remote {
    version: Option<String>,
    error: Option<String>,
}

#[derive(Default)]
struct Shared {
    busy: Option<String>,
    messages: HashMap<String, (bool, String)>,
    remote: HashMap<String, Remote>,
    cfg: Option<(remote::RemoteConfig, bool)>,
    server_status: HashMap<String, Option<status::ServerStatus>>,
    avatar_png: Option<Vec<u8>>,
    account: Option<(String, String)>,
    launcher_update: Option<selfupdate::Update>,
    panel_news: Option<remote::PanelNews>,
    self_updating: bool,
    self_update_error: Option<String>,
    /// Serveur dont le jeu est en cours.
    running: Option<String>,
    /// Connexion Microsoft en cours depuis la page profil.
    login_busy: bool,
}

struct App {
    s: Arc<Mutex<Shared>>,
    progress: Progress,
    cfg: remote::RemoteConfig,
    /// Actualités du fichier de configuration (GitHub), complétées par celles du panneau.
    base_news: Vec<remote::News>,
    base_annonce: (String, String),
    panel: Option<remote::PanelNews>,
    online: bool,
    page: Page,
    settings: BTreeMap<String, instance::Settings>,
    settings_server: String,
    chooser: Option<install_ui::Chooser>,
    confirm_clean: Option<(String, Vec<String>)>,
    journal: Option<(String, String)>,
    tex: HashMap<&'static str, egui::TextureHandle>,
    avatar: Option<egui::TextureHandle>,
    logo: Option<egui::TextureHandle>,
}

fn accent(theme_name: &str) -> (Color32, Color32) {
    match theme_name {
        "apocalypse" => (Color32::from_rgb(178, 36, 30), Color32::from_rgb(214, 52, 40)),
        _ => (Color32::from_rgb(88, 66, 214), Color32::from_rgb(112, 90, 240)),
    }
}

fn feature_icon(label: &str) -> &'static str {
    let l = label.to_lowercase();
    match () {
        _ if l.contains("fantasy") => "🏰",
        _ if l.contains("guilde") || l.contains("communaut") => "👥",
        _ if l.contains("donjon") => "🗡",
        _ if l.contains("magie") => "✨",
        _ if l.contains("dragon") => "🐉",
        _ if l.contains("économie") || l.contains("economie") => "💰",
        _ if l.contains("survie") => "☣",
        _ if l.contains("entreprise") => "🏭",
        _ if l.contains("safe") => "🛡",
        _ if l.contains("armée") || l.contains("armee") => "🎖",
        _ if l.contains("zombie") => "💀",
        _ => "◆",
    }
}

/// « il y a 2 jours » à partir d'une date AAAA-MM-JJ.
fn ago(date: &str) -> String {
    let parse = |s: &str| -> Option<i64> {
        let p: Vec<i64> = s.get(..10)?.split('-').filter_map(|x| x.parse().ok()).collect();
        if p.len() != 3 {
            return None;
        }
        let (y, m, d) = (p[0], p[1], p[2]);
        let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
        Some(365 * y + y / 4 - y / 100 + y / 400 + (153 * (m - 3) + 2) / 5 + d)
    };
    let (Some(a), Some(b)) = (parse(date), parse(&citizen::targets::now_iso())) else { return String::new() };
    match b - a {
        i64::MIN..=0 => "Aujourd'hui".into(),
        1 => "Il y a 1 jour".into(),
        n if n < 30 => format!("Il y a {n} jours"),
        n => format!("Il y a {} mois", n / 30),
    }
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        theme::apply(&cc.egui_ctx);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals.panel_fill = BG_DARK;
        style.visuals.window_fill = CARD;
        style.visuals.override_text_color = Some(TEXT);
        style.text_styles.insert(egui::TextStyle::Body, theme::ui_font(15.0));
        style.text_styles.insert(egui::TextStyle::Button, theme::ui_font(15.0));
        style.text_styles.insert(egui::TextStyle::Small, theme::ui_font(13.0));
        for w in [&mut style.visuals.widgets.inactive, &mut style.visuals.widgets.noninteractive] {
            w.bg_stroke = Stroke::new(1.0_f32, LINE);
            w.weak_bg_fill = Color32::from_rgb(30, 33, 43);
            w.bg_fill = Color32::from_rgb(30, 33, 43);
        }
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(44, 48, 62);
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(112, 90, 240));
        style.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(88, 66, 214);
        style.visuals.selection.bg_fill = Color32::from_rgb(88, 66, 214);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(140, 120, 255));
        style.visuals.extreme_bg_color = Color32::from_rgb(10, 12, 16);
        cc.egui_ctx.set_style(style);

        let embedded: remote::RemoteConfig = serde_json::from_str(include_str!("../../serveurs/launcher.json")).expect("config");
        let s: Arc<Mutex<Shared>> = Default::default();
        let ctx = cc.egui_ctx.clone();
        // Configuration distante, versions disponibles, état des serveurs, profil : en arrière-plan.
        {
            let (s, ctx) = (s.clone(), ctx.clone());
            std::thread::spawn(move || {
                let (cfg, online) = remote::load();
                s.lock().unwrap().cfg = Some((cfg.clone(), online));
                ctx.request_repaint();
                // Actualités du panneau : tout de suite, puis toutes les 30 secondes.
                {
                    let (s, ctx, cfg) = (s.clone(), ctx.clone(), cfg.clone());
                    std::thread::spawn(move || loop {
                        if let Ok(n) = remote::fetch_panel_news(&cfg) {
                            s.lock().unwrap().panel_news = Some(n);
                            ctx.request_repaint();
                        }
                        std::thread::sleep(std::time::Duration::from_secs(30));
                    });
                }
                if let Ok(Some(u)) = selfupdate::check(&cfg.launcher_update_url) {
                    s.lock().unwrap().launcher_update = Some(u);
                    ctx.request_repaint();
                }
                for srv in &cfg.servers {
                    let r = match sync::fetch_manifest(srv) {
                        Ok(m) => Remote { version: Some(m.version), error: None },
                        Err(e) => Remote { version: None, error: Some(format!("{e:#}")) },
                    };
                    s.lock().unwrap().remote.insert(srv.id.clone(), r);
                    ctx.request_repaint();
                }
                loop {
                    for srv in &cfg.servers {
                        let st = if srv.address.is_empty() { None } else { status::ping_address(&srv.address) };
                        s.lock().unwrap().server_status.insert(srv.id.clone(), st);
                    }
                    let acc = instance::active_account();
                    let need_avatar = { let g = s.lock().unwrap(); g.account != acc || g.avatar_png.is_none() };
                    if need_avatar {
                        let png = acc.as_ref().and_then(|(_, id)| {
                            citizen::net::client().get(format!("https://mc-heads.net/avatar/{id}/64")).send().ok()?.bytes().ok().map(|b| b.to_vec())
                        });
                        let mut g = s.lock().unwrap();
                        g.avatar_png = png;
                        g.account = acc;
                    }
                    ctx.request_repaint();
                    std::thread::sleep(std::time::Duration::from_secs(30));
                }
            });
        }
        let mut tex = HashMap::new();
        if let Some(t) = theme::texture(&cc.egui_ctx, "fantasy", include_bytes!("../../assets/fond.png")) {
            tex.insert("fantasy", t);
        }
        if let Some(t) = theme::texture(&cc.egui_ctx, "apocalypse", include_bytes!("../../assets/apocalypse.png")) {
            tex.insert("apocalypse", t);
        }
        let first = embedded.servers.first().map(|x| x.id.clone()).unwrap_or_default();
        Self {
            s,
            progress: Progress::new(),
            base_news: embedded.news.clone(),
            base_annonce: (embedded.annonce.clone(), embedded.annonce_type.clone()),
            panel: None,
            cfg: embedded,
            online: false,
            page: match std::env::args().find_map(|a| a.strip_prefix("--page=").map(String::from)).as_deref() {
                Some("serveurs") => Page::Servers,
                Some("actualites") => Page::News,
                Some("profil") => Page::Profile,
                Some("parametres") => Page::Settings,
                _ => Page::Home,
            },
            settings: instance::load_all(),
            settings_server: first,
            chooser: None,
            confirm_clean: None,
            journal: None,
            tex,
            avatar: None,
            logo: theme::texture(&cc.egui_ctx, "logo", include_bytes!("../../assets/icon.png")),
        }
    }

    /// Actualités du panneau d'abord (les plus récentes), puis celles de la configuration.
    fn merge_news(&mut self) {
        let mut news = vec![];
        let (mut annonce, mut kind) = self.base_annonce.clone();
        if let Some(p) = &self.panel {
            news.extend(p.news.iter().cloned());
            if !p.annonce.trim().is_empty() {
                annonce = p.annonce.clone();
                kind = p.annonce_type.clone();
            }
        }
        news.extend(self.base_news.iter().cloned());
        self.cfg.news = news;
        self.cfg.annonce = annonce;
        self.cfg.annonce_type = kind;
    }

    fn settings_for(&self, id: &str) -> instance::Settings {
        self.settings.get(id).cloned().unwrap_or_default()
    }

    fn busy(&self) -> Option<String> {
        self.s.lock().unwrap().busy.clone()
    }

    fn run(&self, ctx: &egui::Context, server: &remote::ServerDef, job: Job) {
        if self.busy().is_some() {
            return;
        }
        if self.s.lock().unwrap().launcher_update.as_ref().map(|u| u.mandatory).unwrap_or(false) {
            return; // mise à jour obligatoire du launcher d'abord
        }
        if matches!(job, Job::Play) && self.s.lock().unwrap().running.is_some() {
            self.s.lock().unwrap().messages.insert(server.id.clone(), (false, "Le jeu est déjà lancé.".into()));
            return;
        }
        if matches!(job, Job::Play) && server.closed().is_some() && !ctx.input(|i| i.modifiers.shift) {
            self.s.lock().unwrap().messages.insert(server.id.clone(), (false, format!("{} n'est pas encore ouvert. Staff : Maj + clic pour tester.", server.name)));
            return;
        }
        let (s, p, c, srv, st) = (self.s.clone(), self.progress.clone(), ctx.clone(), server.clone(), self.settings_for(&server.id));
        {
            let mut g = s.lock().unwrap();
            g.busy = Some(srv.id.clone());
            g.messages.remove(&srv.id);
        }
        p.reset();
        std::thread::spawn(move || {
            let r: anyhow::Result<String> = (|| match job {
                Job::Play => {
                    let pinned = instance::is_pinned(&srv);
                    let update = (st.auto_update && !pinned) || srv.force_update || instance::installed_version(&srv).is_none();
                    let (exe, rep) = instance::prepare(&srv, &st, update, false, &p)?;
                    // Compte Microsoft : connexion pilotée par le launcher si aucun compte.
                    let accs = prism::accounts();
                    let acc = match accs.iter().find(|a| a.active) {
                        Some(a) => a.clone(),
                        None => prism::login_flow(&p)?,
                    };
                    let _ = prism::set_account(Some(&acc.id), None);
                    s.lock().unwrap().account = Some((acc.name.clone(), acc.id.clone()));
                    p.step(format!("Lancement de {}…", srv.name));
                    let mut child = prism::launch(&exe, &srv.instance, &srv.address)?;
                    s.lock().unwrap().running = Some(srv.id.clone());
                    let (s2, c2, id, name, game) = (s.clone(), c.clone(), srv.id.clone(), srv.name.clone(), instance::game_dir(&srv));
                    let t0 = std::time::SystemTime::now();
                    std::thread::spawn(move || {
                        let _ = child.wait();
                        let crash = std::fs::read_dir(game.join("crash-reports")).ok().and_then(|rd| {
                            rd.flatten()
                                .filter(|e| e.metadata().and_then(|m| m.modified()).map(|t| t > t0).unwrap_or(false))
                                .map(|e| e.file_name().to_string_lossy().to_string())
                                .max()
                        });
                        let mut g = s2.lock().unwrap();
                        g.running = None;
                        if let Some(f) = crash {
                            g.messages.insert(id, (false, format!("{name} s'est fermé à cause d'un crash (rapport : {f}). Essaie « Réparer » dans les réglages du serveur.")));
                        }
                        c2.request_repaint();
                    });
                    let maj = if rep.added + rep.updated + rep.removed > 0 {
                        format!(" ({} ajouté(s), {} mis à jour, {} retiré(s))", rep.added, rep.updated, rep.removed)
                    } else {
                        String::new()
                    };
                    Ok(format!(
                        "{} démarre{maj}. Bon jeu !",
                        srv.name
                    ))
                }
                Job::Verify => {
                    p.step("Vérification des fichiers…");
                    let m = sync::fetch_manifest(&srv)?;
                    let bad = sync::verify(&instance::game_dir(&srv), &m);
                    Ok(if bad.is_empty() {
                        "Tous les fichiers sont intacts.".into()
                    } else {
                        format!("{} fichier(s) à réparer : {}", bad.len(), bad.iter().take(5).cloned().collect::<Vec<_>>().join(", "))
                    })
                }
                Job::Repair { clean } => {
                    let (_, rep) = instance::prepare(&srv, &st, true, clean, &p)?;
                    Ok(format!(
                        "Instance réparée : {} ajouté(s), {} remplacé(s), {} mis de côté.",
                        rep.added, rep.updated, rep.removed
                    ))
                }
                Job::Rollback => {
                    let v = sync::rollback(&instance::game_dir(&srv))?;
                    Ok(format!("Retour à la version {v}. Les mises à jour automatiques sont en pause jusqu'à « Réparer ».",))
                }
            })();
            let mut g = s.lock().unwrap();
            g.busy = None;
            g.messages.insert(srv.id.clone(), match r {
                Ok(m) => (true, m),
                Err(e) => (false, format!("{e:#}")),
            });
            c.request_repaint();
        });
    }

    fn start_self_update(&self, ctx: &egui::Context) {
        let Some(u) = self.s.lock().unwrap().launcher_update.clone() else { return };
        if self.busy().is_some() {
            return;
        }
        let (s, p, c) = (self.s.clone(), self.progress.clone(), ctx.clone());
        {
            let mut g = s.lock().unwrap();
            g.busy = Some("launcher".into());
            g.self_updating = true;
            g.self_update_error = None;
        }
        p.reset();
        std::thread::spawn(move || {
            // apply() relance le launcher et ne revient qu'en cas d'erreur.
            let e = selfupdate::apply(&u, &p).err();
            let mut g = s.lock().unwrap();
            g.busy = None;
            g.self_updating = false;
            g.self_update_error = e.map(|e| format!("{e:#}"));
            c.request_repaint();
        });
    }

    /// Bandeau / fenêtre de mise à jour du launcher.
    fn update_dialog(&mut self, ctx: &egui::Context) {
        let (upd, updating, err) = {
            let g = self.s.lock().unwrap();
            (g.launcher_update.clone(), g.self_updating, g.self_update_error.clone())
        };
        let Some(u) = upd else { return };
        if u.mandatory && !updating && err.is_none() && self.busy().is_none() {
            self.start_self_update(ctx); // obligatoire : on lance tout de suite
        }
        let mut later = false;
        egui::Window::new(RichText::new("Mise à jour du launcher").font(theme::ui_bold(18.0)))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size([440.0, 0.0])
            .show(ctx, |ui| {
                ui.label(RichText::new(format!("Version {} disponible", u.version)).font(theme::ui_bold(20.0)));
                ui.label(RichText::new(format!("Tu as la version {}.", selfupdate::current_version())).color(DIM));
                if !u.notes.is_empty() {
                    ui.add_space(4.0);
                    ui.label(&u.notes);
                }
                ui.add_space(8.0);
                if updating {
                    let st = self.progress.snapshot();
                    ui.label(RichText::new(&st.step).color(LINK));
                    ui.add(egui::ProgressBar::new(if st.total > 0 { st.done as f32 / st.total as f32 } else { 0.0 }).animate(true));
                    ui.label(RichText::new("Le launcher va redémarrer tout seul.").color(DIM));
                } else {
                    if let Some(e) = &err {
                        ui.label(RichText::new(format!("⚠ {e}")).color(theme::ERR));
                    }
                    ui.horizontal(|ui| {
                        let b = egui::Button::new(RichText::new("⟳ Mettre à jour maintenant").font(theme::ui_bold(16.0)).color(TEXT))
                            .fill(Color32::from_rgb(88, 66, 214))
                            .min_size(Vec2::new(220.0, 38.0));
                        if ui.add_enabled(self.busy().is_none(), b).clicked() {
                            self.start_self_update(ctx);
                        }
                        if !u.mandatory && ui.button("Plus tard").clicked() {
                            later = true;
                        }
                    });
                    if u.mandatory {
                        ui.label(RichText::new("Cette mise à jour est obligatoire pour jouer.").color(Color32::from_rgb(230, 180, 70)));
                    }
                }
            });
        if later {
            let mut g = self.s.lock().unwrap();
            g.launcher_update = None;
            g.self_update_error = None;
        }
    }

    fn install_status(&self, srv: &remote::ServerDef) -> (Color32, String) {
        let installed = instance::installed_version(srv);
        let remote_v = self.s.lock().unwrap().remote.get(&srv.id).and_then(|r| r.version.clone());
        match (installed, remote_v) {
            (None, _) => (DIM, "Pas encore installé".into()),
            (Some(v), _) if instance::is_pinned(srv) => (Color32::from_rgb(230, 180, 70), format!("Version précédente ({})", short(&v))),
            (Some(v), Some(r)) if r != v => (Color32::from_rgb(230, 180, 70), format!("Mise à jour disponible ({})", short(&r))),
            (Some(v), _) => (GREEN, format!("Installé (v{})", short(&v))),
        }
    }

    // ---------- Barre latérale ----------
    fn sidebar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, SIDEBAR);
        p.line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0_f32, LINE));
        // Logo
        let logo_r = Rect::from_min_size(rect.min + Vec2::new(22.0, 22.0), Vec2::splat(54.0));
        if let Some(t) = &self.logo {
            p.image(t.id(), logo_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        p.text(logo_r.right_top() + Vec2::new(12.0, 4.0), Align2::LEFT_TOP, "CITIZEN", theme::ui_bold(25.0), TEXT);
        p.text(logo_r.right_top() + Vec2::new(12.0, 30.0), Align2::LEFT_TOP, "LAUNCHER", theme::ui_bold(25.0), TEXT);

        let items = [
            (Page::Home, "🏠", "Accueil"),
            (Page::Servers, "🗄", "Serveurs"),
            (Page::News, "📰", "Actualités"),
            (Page::Profile, "👤", "Mon profil"),
            (Page::Settings, "⚙", "Paramètres"),
        ];
        let mut y = rect.top() + 120.0;
        for (page, icon, label) in items {
            let r = Rect::from_min_size(Pos2::new(rect.left() + 8.0, y), Vec2::new(rect.width() - 16.0, 48.0));
            let resp = ui.interact(r, ui.id().with(label), Sense::click());
            let sel = self.page == page;
            let hov = ui.ctx().animate_bool_responsive(ui.id().with((label, "h")), resp.hovered());
            if sel {
                p.rect_filled(r, CornerRadius::same(6), Color32::from_rgb(36, 40, 70));
                p.rect_filled(Rect::from_min_size(r.min, Vec2::new(4.0, r.height())), CornerRadius::same(2), Color32::from_rgb(112, 90, 240));
            } else if hov > 0.0 {
                p.rect_filled(r, CornerRadius::same(6), Color32::from_white_alpha((14.0 * hov) as u8));
            }
            p.text(Pos2::new(r.left() + 26.0, r.center().y), Align2::CENTER_CENTER, icon, FontId::proportional(20.0), if sel { TEXT } else { DIM });
            p.text(Pos2::new(r.left() + 52.0, r.center().y), Align2::LEFT_CENTER, label, theme::ui_font(17.0), if sel { TEXT } else { DIM });
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.page = page;
            }
            y += 54.0;
        }

        // État en bas
        let busy = self.busy();
        let any_update = self.cfg.servers.iter().any(|s| self.install_status(s).1.starts_with("Mise à jour"));
        let pending = self.s.lock().unwrap().launcher_update.clone();
        let outdated = pending.is_some() || remote::launcher_outdated(&self.cfg);
        let card = Rect::from_min_max(Pos2::new(rect.left() + 14.0, rect.bottom() - 98.0), Pos2::new(rect.right() - 14.0, rect.bottom() - 18.0));
        p.rect_filled(card, CornerRadius::same(8), CARD);
        p.rect_stroke(card, CornerRadius::same(8), Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
        let (icon, col, title) = if busy.is_some() {
            ("⟳", LINK, "Mise à jour en cours")
        } else if outdated {
            ("!", Color32::from_rgb(230, 180, 70), "Mettre à jour le launcher")
        } else if any_update {
            ("↓", Color32::from_rgb(230, 180, 70), "Mods à mettre à jour")
        } else {
            ("✔", GREEN, "Tout est à jour")
        };
        let c = Pos2::new(card.left() + 30.0, card.center().y);
        p.circle_filled(c, 14.0, col);
        p.text(c, Align2::CENTER_CENTER, icon, theme::ui_bold(16.0), BG_DARK);
        p.text(Pos2::new(card.left() + 54.0, card.center().y - 11.0), Align2::LEFT_CENTER, title, theme::ui_bold(15.0), TEXT);
        p.text(
            Pos2::new(card.left() + 54.0, card.center().y + 12.0),
            Align2::LEFT_CENTER,
            format!("v{}{}", env!("CARGO_PKG_VERSION"), if self.online { "" } else { " · hors ligne" }),
            theme::ui_font(13.0),
            DIM,
        );
        if outdated && ui.interact(card, ui.id().with("maj-launcher"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            if pending.is_some() {
                let ctx = ui.ctx().clone();
                self.start_self_update(&ctx);
            } else {
                let _ = open::that("https://github.com/yann62155-collab/citizenlauncher/releases/latest/download/CitizenLauncher-Setup.exe");
            }
        }
    }

    // ---------- En-tête : bandeau + profil ----------
    fn header(&mut self, ui: &mut egui::Ui, rect: Rect, title: &str, subtitle: &str) {
        let p = ui.painter_at(rect);
        let half = rect.width() / 2.0;
        let l = Rect::from_min_size(rect.min, Vec2::new(half + 60.0, rect.height()));
        let r = Rect::from_min_max(Pos2::new(rect.left() + half - 60.0, rect.top()), rect.max);
        if let Some(t) = self.tex.get("fantasy") {
            theme::paint_cover_tint(&p, t, l, Color32::WHITE);
        }
        if let Some(t) = self.tex.get("apocalypse") {
            theme::paint_cover_tint(&p, t, r, Color32::WHITE);
        }
        theme::hgradient(&p, Rect::from_min_max(Pos2::new(rect.left() + half - 140.0, rect.top()), Pos2::new(rect.left() + half + 140.0, rect.bottom())), Color32::TRANSPARENT, Color32::TRANSPARENT);
        // fondu central et vers le bas
        theme::hgradient(&p, Rect::from_min_max(Pos2::new(rect.left() + half - 140.0, rect.top()), Pos2::new(rect.left() + half, rect.bottom())), Color32::TRANSPARENT, Color32::from_black_alpha(150));
        theme::hgradient(&p, Rect::from_min_max(Pos2::new(rect.left() + half, rect.top()), Pos2::new(rect.left() + half + 140.0, rect.bottom())), Color32::from_black_alpha(150), Color32::TRANSPARENT);
        theme::gradient(&p, Rect::from_min_max(Pos2::new(rect.left(), rect.top() + rect.height() * 0.35), rect.max), Color32::TRANSPARENT, BG_DARK);
        p.rect_filled(rect, 0.0, Color32::from_black_alpha(40));
        let c = Pos2::new(rect.center().x, rect.top() + 0.58 * rect.height());
        p.text(c + Vec2::new(2.0, 3.0), Align2::CENTER_CENTER, title, theme::ui_bold(46.0), Color32::from_black_alpha(200));
        p.text(c, Align2::CENTER_CENTER, title, theme::ui_bold(46.0), TEXT);
        p.text(c + Vec2::new(0.0, 40.0), Align2::CENTER_CENTER, subtitle, theme::ui_font(19.0), TEXT);

        // Carte profil
        let acc = self.s.lock().unwrap().account.clone();
        let card = Rect::from_min_size(Pos2::new(rect.right() - 300.0, rect.top() + 14.0), Vec2::new(280.0, 58.0));
        p.rect_filled(card, CornerRadius::same(10), Color32::from_rgba_unmultiplied(14, 16, 22, 225));
        p.rect_stroke(card, CornerRadius::same(10), Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
        let av = Rect::from_min_size(card.min + Vec2::new(10.0, 9.0), Vec2::splat(40.0));
        match &self.avatar {
            Some(t) => {
                p.image(t.id(), av, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                p.rect_filled(av, CornerRadius::same(4), Color32::from_rgb(60, 50, 40));
                p.text(av.center(), Align2::CENTER_CENTER, "?", theme::ui_bold(20.0), TEXT);
            }
        }
        let (name, sub, col) = match &acc {
            Some((n, _)) => (n.clone(), "Compte Minecraft connecté".to_string(), GREEN),
            None => ("Non connecté".to_string(), "Connexion au premier lancement".to_string(), DIM),
        };
        p.text(Pos2::new(av.right() + 12.0, card.center().y - 10.0), Align2::LEFT_CENTER, name, theme::ui_bold(17.0), TEXT);
        p.circle_filled(Pos2::new(av.right() + 17.0, card.center().y + 12.0), 4.0, col);
        p.text(Pos2::new(av.right() + 26.0, card.center().y + 12.0), Align2::LEFT_CENTER, sub, theme::ui_font(13.0), col);
        if ui.interact(card, ui.id().with("profil"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.page = Page::Profile;
        }
    }

    // ---------- Carte d'un univers ----------
    fn server_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect, srv: &remote::ServerDef) {
        let p = ui.painter_at(rect.expand(4.0));
        let hover = ui.rect_contains_pointer(rect);
        let h = ctx.animate_bool_responsive(ui.id().with((&srv.id, "card")), hover);
        let (acc, acc_hi) = accent(&srv.theme);
        p.rect_filled(rect, CornerRadius::same(10), CARD);
        let art = Rect::from_min_size(rect.min, Vec2::new(rect.width(), rect.height() - 150.0));
        if let Some(t) = self.tex.get(if srv.theme == "apocalypse" { "apocalypse" } else { "fantasy" }) {
            let zoom = 1.0 + 0.03 * h;
            let inner = Rect::from_center_size(art.center(), art.size() * zoom);
            theme::paint_cover_anchor(&ui.painter_at(art), t, inner, Color32::WHITE, if srv.theme == "apocalypse" { 0.9 } else { 0.6 });
        }
        theme::gradient(&p, Rect::from_min_max(Pos2::new(art.left(), art.center().y), art.max), Color32::TRANSPARENT, CARD);
        p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0 + h, if h > 0.0 { acc_hi } else { LINE }), egui::StrokeKind::Inside);

        // Logo
        let lc = Pos2::new(art.center().x, art.top() + art.height() * 0.42);
        if srv.theme == "apocalypse" {
            let words: Vec<&str> = srv.name.split_whitespace().collect();
            let (top, bottom) = if words.len() > 1 { (words[..words.len() - 1].join(" "), words[words.len() - 1].to_string()) } else { (String::new(), srv.name.clone()) };
            p.text(lc + Vec2::new(0.0, -34.0) + Vec2::new(2.0, 3.0), Align2::CENTER_CENTER, &top, theme::stencil_font(26.0), Color32::from_black_alpha(220));
            p.text(lc + Vec2::new(0.0, -34.0), Align2::CENTER_CENTER, &top, theme::stencil_font(26.0), Color32::from_rgb(225, 220, 205));
            p.text(lc + Vec2::new(2.0, 13.0), Align2::CENTER_CENTER, &bottom, theme::stencil_font(62.0), Color32::from_black_alpha(220));
            p.text(lc + Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, &bottom, theme::stencil_font(62.0), Color32::from_rgb(232, 226, 210));
        } else {
            p.text(lc + Vec2::new(0.0, -44.0), Align2::CENTER_CENTER, "♛", FontId::proportional(30.0), theme::GOLD);
            p.text(lc + Vec2::new(3.0, 4.0), Align2::CENTER_CENTER, &srv.name, theme::title_font(60.0), Color32::from_black_alpha(220));
            p.text(lc, Align2::CENTER_CENTER, &srv.name, theme::title_font(60.0), Color32::from_rgb(225, 228, 238));
        }
        if !srv.ribbon.is_empty() {
            let rc = lc + Vec2::new(0.0, 58.0);
            let rr = Rect::from_center_size(rc, Vec2::new(210.0, 32.0));
            let fill = if srv.theme == "apocalypse" { Color32::from_rgb(150, 24, 20) } else { Color32::from_rgb(52, 36, 120) };
            p.add(egui::Shape::convex_polygon(
                vec![rr.left_top() + Vec2::new(-14.0, 0.0), rr.right_top() + Vec2::new(14.0, 0.0), rr.right_bottom() + Vec2::new(4.0, 0.0), rr.left_bottom() + Vec2::new(-4.0, 0.0)],
                fill,
                Stroke::new(1.5_f32, if srv.theme == "apocalypse" { Color32::from_rgb(90, 10, 10) } else { theme::GOLD }),
            ));
            let font = if srv.theme == "apocalypse" { theme::stencil_font(18.0) } else { theme::title_font(18.0) };
            p.text(rc, Align2::CENTER_CENTER, &srv.ribbon, font, if srv.theme == "apocalypse" { TEXT } else { theme::GOLD });
        }

        if let Some(b) = srv.closed() {
            let br = Rect::from_min_size(Pos2::new(rect.right() - 16.0 - (24.0 + b.chars().count() as f32 * 8.0), rect.top() + 14.0), Vec2::new(24.0 + b.chars().count() as f32 * 8.0, 28.0));
            p.rect_filled(br, CornerRadius::same(14), Color32::from_rgba_unmultiplied(14, 16, 22, 230));
            p.rect_stroke(br, CornerRadius::same(14), Stroke::new(1.5_f32, Color32::from_rgb(230, 180, 70)), egui::StrokeKind::Inside);
            p.text(br.center(), Align2::CENTER_CENTER, b, theme::ui_bold(12.0), Color32::from_rgb(230, 180, 70));
        }

        // Atouts
        let fy = art.bottom() - 34.0;
        let n = srv.features.len().max(1) as f32;
        for (i, f) in srv.features.iter().enumerate() {
            let x = rect.left() + rect.width() * (i as f32 + 0.5) / n;
            p.text(Pos2::new(x, fy), Align2::CENTER_CENTER, feature_icon(f), FontId::proportional(24.0), TEXT);
            p.text(Pos2::new(x, fy + 26.0), Align2::CENTER_CENTER, f, theme::ui_font(if rect.width() / n < 95.0 { 11.5 } else { 13.0 }), TEXT);
        }

        // Boutons
        let busy = self.busy();
        let mine = busy.as_deref() == Some(srv.id.as_str());
        let closed = srv.closed();
        let staff = ui.input(|i| i.modifiers.shift);
        let btn = Rect::from_min_size(Pos2::new(rect.left() + 26.0, art.bottom() + 20.0), Vec2::new(rect.width() - 26.0 * 2.0 - 66.0, 56.0));
        let resp = ui.interact(btn, ui.id().with((&srv.id, "play")), if busy.is_none() { Sense::click() } else { Sense::hover() });
        let bh = ctx.animate_bool_responsive(ui.id().with((&srv.id, "playh")), resp.hovered() && busy.is_none());
        let col = if (busy.is_some() && !mine) || (closed.is_some() && !staff) { Color32::from_rgb(50, 52, 60) } else { lerp(acc, acc_hi, bh) };
        p.rect_filled(btn, CornerRadius::same(6), col);
        p.rect_stroke(btn, CornerRadius::same(6), Stroke::new(1.0_f32, Color32::from_white_alpha(40)), egui::StrokeKind::Inside);
        let in_game = self.s.lock().unwrap().running.as_deref() == Some(srv.id.as_str());
        let label = if mine {
            "PRÉPARATION…".to_string()
        } else if in_game {
            "EN JEU".to_string()
        } else if closed.is_some() && !staff {
            "BIENTÔT DISPONIBLE".to_string()
        } else if closed.is_some() {
            format!("TESTER {} (STAFF)", srv.name)
        } else {
            format!("JOUER À {}", srv.name)
        };
        let tri = btn.left_center() + Vec2::new(btn.width() / 2.0 - 10.0 - label.len() as f32 * 5.6, 0.0);
        let locked = closed.is_some() && !staff;
        if !mine && !locked {
            p.add(egui::Shape::convex_polygon(vec![tri + Vec2::new(-8.0, -11.0), tri + Vec2::new(10.0, 0.0), tri + Vec2::new(-8.0, 11.0)], TEXT, Stroke::NONE));
        }
        let text_col = if locked { DIM } else { TEXT };
        p.text(btn.center() + Vec2::new(if mine || locked { 0.0 } else { 14.0 }, 0.0), Align2::CENTER_CENTER, &label, theme::ui_bold(19.0), text_col);
        let resp = if locked { resp.on_hover_text("Serveur pas encore ouvert. Staff : Maj + clic pour tester.") } else { resp };
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !locked {
            self.run(ctx, srv, Job::Play);
        }
        let gear = Rect::from_min_size(Pos2::new(btn.right() + 10.0, btn.top()), Vec2::new(56.0, 56.0));
        let gr = ui.interact(gear, ui.id().with((&srv.id, "gear")), Sense::click());
        p.rect_filled(gear, CornerRadius::same(6), if gr.hovered() { Color32::from_rgb(44, 48, 60) } else { Color32::from_rgb(32, 35, 45) });
        p.rect_stroke(gear, CornerRadius::same(6), Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
        p.text(gear.center(), Align2::CENTER_CENTER, "⚙", FontId::proportional(24.0), TEXT);
        if gr.on_hover_text("Paramètres de ce serveur").clicked() {
            self.settings_server = srv.id.clone();
            self.page = Page::Settings;
        }

        // Ligne d'état
        let sy = btn.bottom() + 26.0;
        let msg = self.s.lock().unwrap().messages.get(&srv.id).cloned();
        let (scol, stxt) = match &msg {
            Some((ok, m)) if !mine => (if *ok { GREEN } else { theme::ERR }, m.clone()),
            _ if srv.closed().is_some() && instance::installed_version(srv).is_none() => (Color32::from_rgb(230, 180, 70), "Ouverture prochainement".to_string()),
            _ => self.install_status(srv),
        };
        p.circle_filled(Pos2::new(btn.left() + 8.0, sy), 7.0, scol);
        p.text(Pos2::new(btn.left() + 8.0, sy), Align2::CENTER_CENTER, if scol == theme::ERR { "!" } else if scol == DIM { "" } else { "✔" }, theme::ui_bold(10.0), BG_DARK);
        let max_chars = ((rect.width() - 260.0) / 7.0) as usize;
        let shown: String = if stxt.chars().count() > max_chars { stxt.chars().take(max_chars.saturating_sub(1)).collect::<String>() + "…" } else { stxt.clone() };
        let tr = p.text(Pos2::new(btn.left() + 22.0, sy), Align2::LEFT_CENTER, &shown, theme::ui_font(14.0), TEXT);
        if shown != stxt {
            ui.interact(tr, ui.id().with((&srv.id, "msg")), Sense::hover()).on_hover_text(&stxt);
        }
        let online = self.s.lock().unwrap().server_status.get(&srv.id).cloned().flatten();
        let right = match online {
            Some(st) => format!("{} en ligne · MC {}", st.online, self.minecraft_of(srv)),
            None => format!("Minecraft {} (NeoForge)", self.minecraft_of(srv)),
        };
        p.text(Pos2::new(rect.right() - 24.0, sy), Align2::RIGHT_CENTER, right, theme::ui_font(14.0), TEXT);
    }

    fn minecraft_of(&self, _srv: &remote::ServerDef) -> &'static str {
        config::MC_VERSION
    }

    // ---------- Actualités ----------
    fn news_card(&self, ui: &mut egui::Ui, rect: Rect, n: &remote::News) {
        let p = ui.painter_at(rect);
        p.rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(26, 29, 38));
        let srv = self.cfg.server(&n.server);
        let th = srv.map(|s| s.theme.as_str()).unwrap_or("");
        let thumb = Rect::from_min_size(rect.min + Vec2::new(10.0, 10.0), Vec2::new(150.0, rect.height() - 20.0));
        if let Some(t) = self.tex.get(if th == "apocalypse" { "apocalypse" } else { "fantasy" }) {
            theme::paint_cover_tint(&p, t, thumb, Color32::WHITE);
        }
        let (tag, tcol) = match srv {
            Some(s) => (s.name.clone(), accent(&s.theme).0),
            None => ("ANNONCE".to_string(), Color32::from_rgb(70, 80, 100)),
        };
        let tx = thumb.right() + 18.0;
        let tag_r = Rect::from_min_size(Pos2::new(tx, rect.top() + 14.0), Vec2::new(12.0 + tag.len() as f32 * 8.0, 22.0));
        p.rect_filled(tag_r, CornerRadius::same(4), tcol);
        p.text(tag_r.center(), Align2::CENTER_CENTER, &tag, theme::ui_bold(12.0), TEXT);
        p.text(Pos2::new(rect.right() - 14.0, rect.top() + 25.0), Align2::RIGHT_CENTER, ago(&n.date), theme::ui_font(13.0), DIM);
        if let Some((label, col)) = kind_label(&n.kind) {
            let kr = Rect::from_min_size(Pos2::new(tag_r.right() + 8.0, tag_r.top()), Vec2::new(14.0 + label.chars().count() as f32 * 8.2, 22.0));
            p.rect_stroke(kr, CornerRadius::same(4), Stroke::new(1.0_f32, col), egui::StrokeKind::Inside);
            p.text(kr.center(), Align2::CENTER_CENTER, label, theme::ui_bold(12.0), col);
        }
        p.text(Pos2::new(tx, rect.top() + 54.0), Align2::LEFT_CENTER, &n.title, theme::ui_bold(17.0), TEXT);
        let lay = ui.fonts(|f| f.layout(n.text.clone(), theme::ui_font(14.0), DIM, rect.right() - tx - 14.0));
        p.galley(Pos2::new(tx, rect.top() + 68.0), lay, DIM);
    }

    /// Bandeau d'annonce publié depuis le panneau (maintenance, événement…).
    fn annonce_banner(&self, ui: &mut egui::Ui, rect: Rect) {
        let text = self.cfg.annonce.trim();
        if text.is_empty() {
            return;
        }
        let (label, col) = kind_label(&self.cfg.annonce_type).unwrap_or(("ANNONCE", LINK));
        let p = ui.painter_at(rect);
        p.rect_filled(rect, CornerRadius::same(8), Color32::from_rgba_unmultiplied(14, 16, 22, 235));
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.5_f32, col), egui::StrokeKind::Inside);
        let pulse = (ui.input(|i| i.time) as f32 * 2.0).sin() * 0.5 + 0.5;
        p.circle_filled(Pos2::new(rect.left() + 18.0, rect.center().y), 5.0 + pulse * 2.0, col);
        let lr = p.text(Pos2::new(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, label, theme::ui_bold(13.0), col);
        let max_w = rect.right() - lr.right() - 24.0;
        let galley = ui.fonts(|f| f.layout(text.to_string(), theme::ui_font(15.0), TEXT, f32::INFINITY));
        let shown = if galley.size().x > max_w {
            let n = ((max_w / galley.size().x) * text.chars().count() as f32) as usize;
            text.chars().take(n.saturating_sub(1)).collect::<String>() + "…"
        } else {
            text.to_string()
        };
        p.text(Pos2::new(lr.right() + 12.0, rect.center().y), Align2::LEFT_CENTER, shown, theme::ui_font(15.0), TEXT);
        ui.interact(rect, ui.id().with("annonce"), Sense::hover()).on_hover_text(text);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }

    fn home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, area: Rect) {
        let header = Rect::from_min_size(area.min, Vec2::new(area.width(), 210.0));
        self.header(ui, header, "CHOISIS TON UNIVERS", "Deux serveurs, deux expériences uniques sur Minecraft");
        self.annonce_banner(ui, Rect::from_min_size(Pos2::new(area.left() + 24.0, header.top() + 14.0), Vec2::new(area.width() - 24.0 * 2.0 - 320.0, 40.0)));
        let servers = self.cfg.servers.clone();
        let pad = 24.0;
        let cards_top = header.bottom() - 6.0;
        let news_h = 196.0;
        let bar_h = 60.0;
        let cards_h = (area.bottom() - cards_top - news_h - bar_h - 40.0).max(370.0);
        let n = servers.len().max(1) as f32;
        let w = (area.width() - pad * (n + 1.0)) / n;
        for (i, srv) in servers.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(area.left() + pad + i as f32 * (w + pad), cards_top), Vec2::new(w, cards_h));
            self.server_card(ui, ctx, r, srv);
        }
        // Actualités du réseau
        let nr = Rect::from_min_size(Pos2::new(area.left() + pad, cards_top + cards_h + 16.0), Vec2::new(area.width() - pad * 2.0, news_h - 8.0));
        let p = ui.painter_at(nr);
        p.rect_filled(nr, CornerRadius::same(10), CARD);
        p.rect_stroke(nr, CornerRadius::same(10), Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
        p.text(nr.left_top() + Vec2::new(22.0, 28.0), Align2::LEFT_CENTER, "📰  Actualités du réseau", theme::ui_bold(21.0), TEXT);
        let all = p.text(nr.right_top() + Vec2::new(-22.0, 28.0), Align2::RIGHT_CENTER, "Toutes les actualités  →", theme::ui_font(15.0), LINK);
        if ui.interact(all, ui.id().with("allnews"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.page = Page::News;
        }
        let news: Vec<remote::News> = self.cfg.news.iter().take(2).cloned().collect();
        if news.is_empty() {
            p.text(nr.center() + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "Aucune actualité pour le moment.", theme::ui_font(15.0), DIM);
        }
        let cw = (nr.width() - 22.0 * 2.0 - 16.0) / 2.0;
        for (i, n) in news.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(nr.left() + 22.0 + i as f32 * (cw + 16.0), nr.top() + 52.0), Vec2::new(cw, nr.height() - 66.0));
            self.news_card(ui, r, n);
        }
        self.download_bar(ui, Rect::from_min_size(Pos2::new(area.left() + pad, area.bottom() - bar_h - 10.0), Vec2::new(area.width() - pad * 2.0, bar_h)));
    }

    fn download_bar(&self, ui: &mut egui::Ui, rect: Rect) {
        let p = ui.painter_at(rect);
        p.rect_filled(rect, CornerRadius::same(10), CARD);
        p.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
        // petit bloc d'herbe
        let b = Rect::from_center_size(Pos2::new(rect.left() + 36.0, rect.center().y), Vec2::splat(30.0));
        p.rect_filled(b, CornerRadius::same(3), Color32::from_rgb(121, 85, 58));
        p.rect_filled(Rect::from_min_size(b.min, Vec2::new(30.0, 10.0)), CornerRadius::same(3), Color32::from_rgb(98, 170, 70));
        let st = self.progress.snapshot();
        let busy = self.busy().is_some();
        let (txt, frac) = if busy {
            let f = if st.total > 0 { st.done as f32 / st.total as f32 } else { -1.0 };
            let t = if st.total > 0 { format!("{}  ({} / {})", st.step, st.done, st.total) } else { st.step.clone() };
            (t, f)
        } else {
            ("Aucun téléchargement en cours".to_string(), 0.0)
        };
        p.text(Pos2::new(rect.left() + 70.0, rect.top() + 20.0), Align2::LEFT_CENTER, txt, theme::ui_font(14.0), DIM);
        let bar = Rect::from_min_max(Pos2::new(rect.left() + 70.0, rect.top() + 38.0), Pos2::new(rect.right() - 20.0, rect.top() + 46.0));
        p.rect_filled(bar, CornerRadius::same(4), Color32::from_rgb(40, 44, 55));
        if busy {
            let fill = if frac >= 0.0 {
                Rect::from_min_size(bar.min, Vec2::new(bar.width() * frac, bar.height()))
            } else {
                let t = (ui.input(|i| i.time) as f32 * 0.5).fract();
                Rect::from_min_size(Pos2::new(bar.left() + bar.width() * t * 0.8, bar.top()), Vec2::new(bar.width() * 0.2, bar.height()))
            };
            theme::hgradient(&p, fill, Color32::from_rgb(88, 66, 214), Color32::from_rgb(140, 120, 255));
        }
    }

    // ---------- Pages ----------
    fn page_frame(&mut self, ui: &mut egui::Ui, area: Rect, title: &str, subtitle: &str) -> egui::Ui {
        let header = Rect::from_min_size(area.min, Vec2::new(area.width(), 170.0));
        self.header(ui, header, title, subtitle);
        let body = Rect::from_min_max(Pos2::new(area.left() + 28.0, header.bottom() + 6.0), area.max - Vec2::new(28.0, 16.0));
        ui.new_child(egui::UiBuilder::new().max_rect(body))
    }

    fn servers_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, area: Rect) {
        let mut b = self.page_frame(ui, area, "SERVEURS", "Deux instances séparées : leurs fichiers ne se mélangent jamais");
        let servers = self.cfg.servers.clone();
        egui::ScrollArea::vertical().show(&mut b, |ui| {
            for srv in &servers {
                let (acc, _) = accent(&srv.theme);
                egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(10).inner_margin(18).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&srv.name).font(theme::ui_bold(22.0)).color(TEXT));
                        ui.label(RichText::new(&srv.ribbon).font(theme::ui_bold(12.0)).color(acc));
                    });
                    ui.label(RichText::new(&srv.tagline).color(DIM));
                    ui.add_space(4.0);
                    let rem = self.s.lock().unwrap().remote.get(&srv.id).cloned().unwrap_or_default();
                    let online = self.s.lock().unwrap().server_status.get(&srv.id).cloned().flatten();
                    egui::Grid::new(("g", &srv.id)).num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                        ui.label(RichText::new("Adresse").color(DIM));
                        ui.label(if srv.address.is_empty() { "pas encore annoncée".to_string() } else { srv.address.clone() });
                        ui.end_row();
                        ui.label(RichText::new("État").color(DIM));
                        ui.label(match online {
                            Some(s) => RichText::new(format!("Ouvert · {} / {} joueurs", s.online, s.max)).color(GREEN),
                            None => RichText::new("Fermé ou injoignable").color(DIM),
                        });
                        ui.end_row();
                        ui.label(RichText::new("Version installée").color(DIM));
                        ui.label(instance::installed_version(srv).unwrap_or_else(|| "aucune".into()));
                        ui.end_row();
                        ui.label(RichText::new("Version disponible").color(DIM));
                        ui.label(rem.version.clone().or(rem.error.clone().map(|e| format!("indisponible ({e})"))).unwrap_or_else(|| "recherche…".into()));
                        ui.end_row();
                        ui.label(RichText::new("Dossier").color(DIM));
                        ui.label(RichText::new(instance::game_dir(srv).display().to_string()).monospace().size(12.0));
                        ui.end_row();
                    });
                    ui.add_space(6.0);
                    self.server_actions(ui, ctx, srv);
                });
                ui.add_space(12.0);
            }
        });
    }

    fn server_actions(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, srv: &remote::ServerDef) {
        let busy = self.busy().is_some();
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!busy, |ui| {
                if ui.button(RichText::new(format!("▶ Jouer à {}", srv.name)).strong()).clicked() {
                    self.run(ctx, srv, Job::Play);
                }
                if ui.button("🔍 Vérifier les fichiers").clicked() {
                    self.run(ctx, srv, Job::Verify);
                }
                if ui.button("🛠 Réparer / mettre à jour").clicked() {
                    self.run(ctx, srv, Job::Repair { clean: false });
                }
                if ui.button("♻ Mods en trop…").on_hover_text("Liste les mods ajoutés à la main qui ne sont pas dans le pack").clicked() {
                    let list = sync::fetch_manifest(srv).map(|m| sync::untracked(&instance::game_dir(srv), &m)).unwrap_or_default();
                    self.confirm_clean = Some((srv.id.clone(), list));
                }
                let has_backup = !sync::backups(&instance::game_dir(srv)).is_empty();
                if ui.add_enabled(has_backup, egui::Button::new("↶ Version précédente")).clicked() {
                    self.run(ctx, srv, Job::Rollback);
                }
            });
            if ui.button("🗁 Dossier").clicked() {
                let d = instance::game_dir(srv);
                let _ = std::fs::create_dir_all(&d);
                let _ = open::that(d);
            }
            if ui.button("📜 Journal").clicked() {
                self.journal = Some((srv.name.clone(), sync::journal(&instance::game_dir(srv))));
            }
        });
        if let Some((ok, m)) = self.s.lock().unwrap().messages.get(&srv.id) {
            ui.label(RichText::new(m).color(if *ok { GREEN } else { theme::ERR }));
        }
    }

    fn news_page(&mut self, ui: &mut egui::Ui, area: Rect) {
        let mut b = self.page_frame(ui, area, "ACTUALITÉS", "Annonces, événements et maintenances des deux serveurs");
        let news = self.cfg.news.clone();
        if !self.cfg.annonce.trim().is_empty() {
            let (r, _) = b.allocate_exact_size(Vec2::new(b.available_width(), 42.0), Sense::hover());
            self.annonce_banner(&mut b, r);
            b.add_space(6.0);
        }
        egui::ScrollArea::vertical().show(&mut b, |ui| {
            for n in &news {
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), Sense::hover());
                self.news_card(ui, r, n);
                ui.add_space(10.0);
            }
            if news.is_empty() {
                ui.label(RichText::new("Aucune actualité pour le moment.").color(DIM));
            }
        });
    }

    fn profile_page(&mut self, ui: &mut egui::Ui, area: Rect) {
        let mut b = self.page_frame(ui, area, "MON PROFIL", "Ton compte Minecraft et tes instances");
        let acc = self.s.lock().unwrap().account.clone();
        egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(10).inner_margin(20).show(&mut b, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(t) = &self.avatar {
                    ui.add(egui::Image::new(t).fit_to_exact_size(Vec2::splat(96.0)));
                }
                ui.vertical(|ui| {
                    match &acc {
                        Some((n, id)) => {
                            ui.label(RichText::new(n).font(theme::ui_bold(28.0)));
                            ui.label(RichText::new("Compte Minecraft Java connecté").color(GREEN));
                            ui.label(RichText::new(format!("UUID : {id}")).monospace().size(12.0).color(DIM));
                        }
                        None => {
                            ui.label(RichText::new("Aucun compte connecté").font(theme::ui_bold(26.0)));
                            ui.label(RichText::new("Clique sur « Gérer mes comptes » ou lance un serveur : la connexion Microsoft s'ouvre automatiquement.").color(DIM));
                        }
                    }
                });
            });
            ui.add_space(10.0);
            ui.label(
                RichText::new("La connexion se fait sur la page officielle de Microsoft : ton mot de passe ne passe jamais par le launcher Citizen.")
                    .color(DIM),
            );
            ui.add_space(10.0);
            let accounts = citizen::prism::accounts();
            let running = self.s.lock().unwrap().running.is_some();
            let login_busy = self.s.lock().unwrap().login_busy;
            let mut action: Option<(Option<String>, Option<String>)> = None;
            for a in &accounts {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&a.name).font(theme::ui_bold(17.0)));
                    if a.active {
                        ui.label(RichText::new("● utilisé pour jouer").color(GREEN));
                    } else if ui.add_enabled(!running, egui::Button::new("Utiliser ce compte")).clicked() {
                        action = Some((Some(a.id.clone()), None));
                    }
                    if ui.add_enabled(!running, egui::Button::new("Se déconnecter")).clicked() {
                        action = Some((None, Some(a.id.clone())));
                    }
                });
            }
            if let Some((u, r)) = action {
                let _ = citizen::prism::set_account(u.as_deref(), r.as_deref());
                if r.is_some() {
                    if let Some(first) = citizen::prism::accounts().first() {
                        let _ = citizen::prism::set_account(Some(&first.id), None);
                    }
                }
                let mut g = self.s.lock().unwrap();
                g.account = instance::active_account();
                g.avatar_png = None;
            }
            ui.add_space(8.0);
            let label = if login_busy {
                "Connexion en cours…"
            } else if accounts.is_empty() {
                "🔑 Se connecter avec Microsoft"
            } else {
                "➕ Ajouter un autre compte Microsoft"
            };
            if ui.add_enabled(!login_busy && !running && self.busy().is_none(), egui::Button::new(RichText::new(label).strong())).clicked() {
                let (s, p, c) = (self.s.clone(), self.progress.clone(), ui.ctx().clone());
                s.lock().unwrap().login_busy = true;
                std::thread::spawn(move || {
                    let r = citizen::prism::login_flow(&p);
                    let mut g = s.lock().unwrap();
                    g.login_busy = false;
                    match r {
                        Ok(a) => {
                            g.account = Some((a.name, a.id));
                            g.avatar_png = None;
                        }
                        Err(e) => {
                            g.messages.insert("profil".into(), (false, format!("{e:#}")));
                        }
                    }
                    c.request_repaint();
                });
            }
            if let Some((_, m)) = self.s.lock().unwrap().messages.get("profil").cloned() {
                ui.label(RichText::new(m).color(Color32::from_rgb(230, 120, 100)));
            }
        });
    }

    fn settings_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, area: Rect) {
        let mut b = self.page_frame(ui, area, "PARAMÈTRES", "Des réglages différents pour chaque serveur");
        let servers = self.cfg.servers.clone();
        egui::ScrollArea::vertical().show(&mut b, |ui| {
            ui.horizontal(|ui| {
                for srv in &servers {
                    let sel = self.settings_server == srv.id;
                    let (acc, _) = accent(&srv.theme);
                    let btn = egui::Button::new(RichText::new(&srv.name).font(theme::ui_bold(16.0)))
                        .fill(if sel { acc } else { CARD })
                        .stroke(Stroke::new(1.0_f32, LINE))
                        .min_size(Vec2::new(180.0, 38.0));
                    if ui.add(btn).clicked() {
                        self.settings_server = srv.id.clone();
                    }
                }
            });
            ui.add_space(8.0);
            let Some(srv) = servers.iter().find(|s| s.id == self.settings_server).cloned() else { return };
            let mut st = self.settings_for(&srv.id);
            let before = st.clone();
            egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(10).inner_margin(18).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Java et performances").font(theme::ui_bold(18.0)));
                egui::Grid::new("reg").num_columns(2).spacing([20.0, 10.0]).show(ui, |ui| {
                    ui.label("Mémoire (RAM)");
                    ui.add(egui::Slider::new(&mut st.ram_mb, 2048..=16384).step_by(512.0).custom_formatter(|v, _| format!("{:.1} Go", v / 1024.0)));
                    ui.end_row();
                    ui.label("Arguments JVM");
                    ui.add(egui::TextEdit::singleline(&mut st.jvm_args).desired_width(420.0));
                    ui.end_row();
                    ui.label("Java");
                    ui.add(egui::TextEdit::singleline(&mut st.java_path).hint_text("Automatique (Java 21 installé par Citizen)").desired_width(420.0));
                    ui.end_row();
                    ui.label("Résolution");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut st.width).range(800..=7680));
                        ui.label("×");
                        ui.add(egui::DragValue::new(&mut st.height).range(600..=4320));
                    });
                    ui.end_row();
                    ui.label("Plein écran");
                    ui.checkbox(&mut st.fullscreen, "Démarrer en plein écran");
                    ui.end_row();
                    ui.label("Mises à jour");
                    ui.checkbox(&mut st.auto_update, "Télécharger automatiquement avant de jouer");
                    ui.end_row();
                });
                ui.label(RichText::new("Les réglages graphiques du jeu (distance de rendu, shaders…) se règlent dans Minecraft et sont gardés par instance.").size(13.0).color(DIM));
            });
            if st != before {
                self.settings.insert(srv.id.clone(), st);
                instance::save_all(&self.settings);
            }
            ui.add_space(10.0);
            egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(10).inner_margin(18).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Fichiers de l'instance").font(theme::ui_bold(18.0)));
                self.server_actions(ui, ctx, &srv);
            });
            ui.add_space(10.0);
            egui::Frame::new().fill(CARD).stroke(Stroke::new(1.0_f32, LINE)).corner_radius(10).inner_margin(18).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Général").font(theme::ui_bold(18.0)));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Répertoire d'installation :").color(DIM));
                    ui.label(RichText::new(config::root_dir().display().to_string()).monospace().size(12.0));
                    if ui.button("🗁 Ouvrir").clicked() {
                        let _ = std::fs::create_dir_all(config::root_dir());
                        let _ = open::that(config::root_dir());
                    }
                });
                if ui.button("📦 Installer Citizen sur un autre launcher (officiel, CurseForge, Modrinth…)").clicked() {
                    self.chooser = Some(install_ui::Chooser::new());
                }
            });
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(ch) = self.chooser.as_mut() {
            let mut open = true;
            egui::Window::new(RichText::new("Installer sur un autre launcher").font(theme::ui_bold(18.0)))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size([560.0, 0.0])
                .show(ctx, |ui| ch.ui(ui, ctx, 300.0));
            if !open {
                self.chooser = None;
            }
        }
        if let Some((title, text)) = self.journal.clone() {
            let mut open = true;
            egui::Window::new(format!("Journal des mises à jour — {title}")).open(&mut open).default_size([700.0, 420.0]).show(ctx, |ui| {
                egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                    ui.label(RichText::new(if text.is_empty() { "Aucune mise à jour pour le moment." } else { &text }).monospace().size(12.0));
                });
            });
            if !open {
                self.journal = None;
            }
        }
        if let Some((id, list)) = self.confirm_clean.clone() {
            let mut open = true;
            let mut close = false;
            egui::Window::new("Mods en trop").open(&mut open).collapsible(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                if list.is_empty() {
                    ui.label("Aucun mod en trop : tout correspond au pack du serveur.");
                } else {
                    ui.label("Ces fichiers ont été ajoutés à la main et ne font pas partie du pack. Ils peuvent empêcher de rejoindre le serveur. Ils seront mis de côté (sauvegardés), pas supprimés :");
                    for f in &list {
                        ui.label(RichText::new(f).monospace().size(12.0));
                    }
                    if ui.button(RichText::new("Les mettre de côté").strong()).clicked() {
                        if let Some(srv) = self.cfg.server(&id).cloned() {
                            self.run(ctx, &srv, Job::Repair { clean: true });
                        }
                        close = true;
                    }
                }
            });
            if !open || close {
                self.confirm_clean = None;
            }
        }
    }
}

fn kind_label(kind: &str) -> Option<(&'static str, Color32)> {
    match kind {
        "evenement" => Some(("ÉVÉNEMENT", Color32::from_rgb(230, 180, 70))),
        "maintenance" => Some(("MAINTENANCE", Color32::from_rgb(235, 115, 100))),
        "maj" => Some(("MISE À JOUR", Color32::from_rgb(110, 160, 255))),
        _ => None,
    }
}

fn short(v: &str) -> String {
    v.split('+').next().unwrap_or(v).to_string()
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Mises à jour venues des fils d'arrière-plan
        let (new_cfg, new_news, new_avatar) = {
            let mut g = self.s.lock().unwrap();
            (g.cfg.take(), g.panel_news.take(), g.avatar_png.take())
        };
        if let Some((cfg, online)) = new_cfg {
            self.base_news = cfg.news.clone();
            self.base_annonce = (cfg.annonce.clone(), cfg.annonce_type.clone());
            self.cfg = cfg;
            self.online = online;
            self.merge_news();
        }
        if let Some(n) = new_news {
            self.panel = Some(n);
            self.merge_news();
        }
        if let Some(png) = new_avatar {
            self.avatar = theme::texture(ctx, "avatar", &png);
        }
        if self.busy().is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG_DARK)).show(ctx, |ui| {
            let full = ui.max_rect();
            let side = Rect::from_min_size(full.min, Vec2::new(SIDEBAR_W, full.height()));
            let main = Rect::from_min_max(Pos2::new(side.right(), full.top()), full.max);
            self.sidebar(ui, side);
            match self.page {
                Page::Home => self.home(ui, ctx, main),
                Page::Servers => self.servers_page(ui, ctx, main),
                Page::News => self.news_page(ui, main),
                Page::Profile => self.profile_page(ui, main),
                Page::Settings => self.settings_page(ui, ctx, main),
            }
        });
        self.dialogs(ctx);
        self.update_dialog(ctx);
    }
}

fn main() -> eframe::Result<()> {
    selfupdate::cleanup();
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Citizen Launcher")
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([1180.0, 780.0]);
    if let Some(icon) = theme::load_icon() {
        vp = vp.with_icon(icon);
    }
    eframe::run_native("Citizen Launcher", eframe::NativeOptions { viewport: vp, ..Default::default() }, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
