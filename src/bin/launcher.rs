//! Launcher Citizen : connexion Microsoft, compte Citizen, installation et lancement.
#![cfg_attr(windows, windows_subsystem = "windows")]

use citizen::{install_ui, auth, citizen_api, config, java, minecraft, servers, status, theme, updater, Progress};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Serialize, Deserialize, Clone)]
struct Settings {
    ram_mb: u32,
    close_on_launch: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self { ram_mb: config::RAM_DEFAULT_MB, close_on_launch: true }
    }
}
fn settings_path() -> std::path::PathBuf {
    config::root_dir().join("reglages.json")
}
fn load_settings() -> Settings {
    std::fs::read_to_string(settings_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_settings(s: &Settings) {
    let _ = std::fs::create_dir_all(config::root_dir());
    let _ = std::fs::write(settings_path(), serde_json::to_string_pretty(s).unwrap_or_default());
}

#[derive(Default)]
struct Shared {
    busy: bool,
    device: Option<auth::DeviceCode>,
    cancel: bool,
    account: Option<auth::SavedAccount>,
    session: Option<auth::McSession>,
    error: Option<String>,
    info: Option<String>,
    game_running: bool,
    close_now: bool,
}

struct App {
    s: Arc<Mutex<Shared>>,
    progress: Progress,
    settings: Settings,
    login: String,
    password: String,
    show_log: bool,
    show_settings: bool,
    chooser: Option<install_ui::Chooser>,
    fond: Option<egui::TextureHandle>,
    /// None = en cours de vérification ; Some(None) = hors ligne.
    server: Arc<Mutex<Option<Option<status::ServerStatus>>>>,
    news: Arc<Mutex<Vec<status::News>>>,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        theme::apply(&cc.egui_ctx);
        let shared = Shared { account: auth::load_account(), ..Default::default() };
        let server: Arc<Mutex<Option<Option<status::ServerStatus>>>> = Default::default();
        let news: Arc<Mutex<Vec<status::News>>> = Default::default();
        {
            let (server, news, ctx) = (server.clone(), news.clone(), cc.egui_ctx.clone());
            std::thread::spawn(move || loop {
                *server.lock().unwrap() = Some(status::ping());
                if news.lock().unwrap().is_empty() {
                    *news.lock().unwrap() = status::news();
                }
                ctx.request_repaint();
                std::thread::sleep(std::time::Duration::from_secs(30));
            });
        }
        Self {
            show_settings: false,
            // `CitizenLauncher --mon-launcher` ouvre directement le choix du launcher.
            chooser: std::env::args().any(|a| a == "--mon-launcher").then(|| install_ui::Chooser::new(false)),
            fond: theme::background(&cc.egui_ctx),
            server,
            news,
            s: Arc::new(Mutex::new(shared)),
            progress: Progress::new(),
            settings: load_settings(),
            login: String::new(),
            password: String::new(),
            show_log: false,
        }
    }

    fn spawn(&self, ctx: &egui::Context, f: impl FnOnce(&Arc<Mutex<Shared>>, &Progress) -> anyhow::Result<()> + Send + 'static) {
        let s = self.s.clone();
        let p = self.progress.clone();
        let ctx = ctx.clone();
        {
            let mut g = s.lock().unwrap();
            g.busy = true;
            g.error = None;
            g.info = None;
        }
        p.reset();
        std::thread::spawn(move || {
            let r = f(&s, &p);
            let mut g = s.lock().unwrap();
            g.busy = false;
            g.device = None;
            if let Err(e) = r {
                g.error = Some(format!("{e:#}"));
                p.finish(Some(format!("{e:#}")));
            } else {
                p.finish(None);
            }
            ctx.request_repaint();
        });
    }

    fn microsoft_login(&self, ctx: &egui::Context) {
        let ctx2 = ctx.clone();
        self.spawn(ctx, move |s, _p| {
            let dc = auth::start_device_code()?;
            ctx2.copy_text(dc.user_code.clone());
            let _ = open::that(&dc.verification_uri);
            {
                let mut g = s.lock().unwrap();
                g.device = Some(dc.clone());
                g.cancel = false;
            }
            ctx2.request_repaint();
            let s2 = s.clone();
            let (access, refresh) = auth::wait_device_code(&dc, move || s2.lock().unwrap().cancel)?;
            s.lock().unwrap().device = None;
            let session = auth::minecraft_login(&access, &refresh)?;
            let mut acc = s.lock().unwrap().account.clone().unwrap_or_default();
            if acc.uuid != session.uuid {
                acc.citizen_token.clear();
                acc.citizen_pseudo.clear();
            }
            acc.name = session.name.clone();
            acc.uuid = session.uuid.clone();
            acc.refresh_token = session.refresh_token.clone();
            auth::save_account(&acc)?;
            let mut g = s.lock().unwrap();
            g.account = Some(acc);
            g.session = Some(session);
            Ok(())
        });
    }

    fn citizen_login(&self, ctx: &egui::Context) {
        let (login, password) = (self.login.trim().to_string(), self.password.clone());
        self.spawn(ctx, move |s, p| {
            p.step("Connexion au compte Citizen…");
            let (token, pseudo) = citizen_api::login(&login, &password)?;
            let session = fresh_session(s)?;
            p.step("Liaison avec ton compte Minecraft…");
            citizen_api::link(&token, &session)?;
            let mut g = s.lock().unwrap();
            if let Some(acc) = g.account.as_mut() {
                acc.citizen_token = token;
                acc.citizen_pseudo = pseudo;
                auth::save_account(acc)?;
            }
            g.info = Some("Compte Citizen relié !".into());
            Ok(())
        });
    }

    fn play(&self, ctx: &egui::Context) {
        let settings = self.settings.clone();
        let ctx2 = ctx.clone();
        self.spawn(ctx, move |s, p| {
            p.step("Connexion à Minecraft…");
            let session = fresh_session(s)?;
            let acc = s.lock().unwrap().account.clone().unwrap_or_default();
            if config::REQUIRE_CITIZEN_ACCOUNT || !acc.citizen_token.is_empty() {
                p.step("Vérification du compte Citizen…");
                match citizen_api::me(&acc.citizen_token) {
                    Ok((_, linked)) => {
                        if linked.as_deref() != Some(session.name.as_str()) {
                            citizen_api::link(&acc.citizen_token, &session)?;
                        }
                    }
                    Err(e) => {
                        let mut g = s.lock().unwrap();
                        if let Some(a) = g.account.as_mut() {
                            a.citizen_token.clear();
                            let _ = auth::save_account(a);
                        }
                        anyhow::bail!("compte Citizen : {e}. Reconnecte-toi.");
                    }
                }
            }
            let java_console = java::ensure_java(p, false)?;
            let java_gui = java::ensure_java(p, true)?;
            minecraft::prepare(p, &java_console)?;
            updater::install_updater(&config::game_dir().join("mods"), p)?;
            servers::add_citizen(&config::game_dir())?;
            let mut child = minecraft::launch(
                &minecraft::LaunchAccount {
                    name: session.name.clone(),
                    uuid: session.uuid.clone(),
                    access_token: session.access_token.clone(),
                    xuid: session.xuid.clone(),
                },
                settings.ram_mb,
                &java_gui,
                p,
            )?;
            {
                let mut g = s.lock().unwrap();
                g.game_running = true;
                g.info = Some("Minecraft démarre… Bon jeu sur Citizen !".into());
                if settings.close_on_launch {
                    g.close_now = true;
                }
            }
            ctx2.request_repaint();
            let status = child.wait()?;
            s.lock().unwrap().game_running = false;
            if !status.success() {
                anyhow::bail!(
                    "Minecraft s'est arrêté avec une erreur. Détails : {}",
                    config::root_dir().join("dernier-lancement.log").display()
                );
            }
            Ok(())
        });
    }
}

/// Session Minecraft valide (réutilise ou rafraîchit la connexion Microsoft).
fn fresh_session(s: &Arc<Mutex<Shared>>) -> anyhow::Result<auth::McSession> {
    let acc = s.lock().unwrap().account.clone();
    let acc = acc.ok_or_else(|| anyhow::anyhow!("connecte-toi d'abord avec Microsoft"))?;
    let (access, refresh) = auth::refresh(&acc.refresh_token)?;
    let session = auth::minecraft_login(&access, &refresh)?;
    let mut g = s.lock().unwrap();
    if let Some(a) = g.account.as_mut() {
        a.refresh_token = refresh;
        a.name = session.name.clone();
        let _ = auth::save_account(a);
    }
    g.session = Some(session.clone());
    Ok(session)
}

const PANEL_W: f32 = 380.0;

impl App {
    /// Partie gauche : illustration, titre, état du serveur, chroniques.
    fn hero(&self, ui: &mut egui::Ui, area: Rect) {
        let p = ui.painter_at(area);
        // Titre
        let title_pos = Pos2::new(area.left() + 48.0, area.top() + 44.0);
        theme::shadow_text(&p, title_pos, Align2::LEFT_TOP, "CITIZEN", theme::title_font(66.0), theme::GOLD);
        let sub = Pos2::new(title_pos.x + 4.0, title_pos.y + 82.0);
        theme::shadow_text(&p, sub, Align2::LEFT_TOP, "Le Royaume  ·  Saison 2", theme::bold_font(22.0), theme::PARCHMENT);
        p.line_segment(
            [Pos2::new(sub.x, sub.y + 36.0), Pos2::new(sub.x + 260.0, sub.y + 36.0)],
            Stroke::new(1.0_f32, theme::GOLD_DIM),
        );

        // État du serveur
        let st = self.server.lock().unwrap().clone();
        let (dot, txt) = match st {
            None => (theme::MUTED, "Recherche du royaume…".to_string()),
            Some(None) => (theme::ERR, "Serveur fermé pour le moment".to_string()),
            Some(Some(s)) => (
                theme::OK,
                format!("Serveur ouvert  ·  {} aventurier{} en ligne", s.online, if s.online > 1 { "s" } else { "" }),
            ),
        };
        let pill = Rect::from_min_size(Pos2::new(sub.x - 4.0, sub.y + 50.0), Vec2::new(330.0, 32.0));
        p.rect_filled(pill, 16.0, Color32::from_black_alpha(150));
        p.rect_stroke(pill, 16.0, Stroke::new(1.0_f32, theme::GOLD_DIM), egui::StrokeKind::Inside);
        let c = Pos2::new(pill.left() + 18.0, pill.center().y);
        p.circle_filled(c, 9.0, dot.gamma_multiply(0.25));
        p.circle_filled(c, 5.0, dot);
        p.text(Pos2::new(pill.left() + 34.0, pill.center().y), Align2::LEFT_CENTER, txt, egui::FontId::proportional(16.0), theme::PARCHMENT);

        // Chroniques du royaume (en bas à gauche)
        let news = self.news.lock().unwrap().clone();
        let box_rect = Rect::from_min_max(
            Pos2::new(area.left() + 40.0, area.bottom() - 40.0 - (58.0 + 54.0 * news.len().min(3) as f32)),
            Pos2::new(area.left() + 40.0 + 400.0, area.bottom() - 40.0),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(box_rect));
        theme::card(&mut child, |ui| {
            theme::section(ui, "Chroniques du royaume");
            for n in news.iter().take(3) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&n.title).font(theme::bold_font(17.0)).color(theme::PARCHMENT));
                    if !n.date.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(&n.date).size(14.0).color(theme::MUTED));
                        });
                    }
                });
                ui.add_space(-6.0);
                ui.label(RichText::new(&n.text).size(15.0).color(theme::MUTED));
            }
        });
    }

    /// Panneau de droite : comptes, bouton Jouer, outils.
    fn panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (busy, device, account, error, info, running) = {
            let g = self.s.lock().unwrap();
            (g.busy, g.device.clone(), g.account.clone(), g.error.clone(), g.info.clone(), g.game_running)
        };
        let ms_ok = account.as_ref().map(|a| !a.refresh_token.is_empty()).unwrap_or(false);
        let citizen_ok = account.as_ref().map(|a| !a.citizen_token.is_empty()).unwrap_or(false);

        ui.add_space(26.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("TON AVENTURE").font(theme::title_font(22.0)).color(theme::GOLD));
            theme::ornament(ui, 200.0);
        });
        ui.add_space(6.0);

        // Compte Minecraft
        theme::section(ui, "Compte Minecraft");
        if let Some(dc) = &device {
            theme::card(ui, |ui| {
                ui.label(RichText::new("Entre ce code sur la page Microsoft (déjà copié) :").size(15.0));
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(&dc.user_code).font(theme::title_font(30.0)).color(theme::GOLD));
                });
                ui.horizontal(|ui| {
                    if theme::small_button(ui, "Ouvrir la page").clicked() {
                        let _ = open::that(&dc.verification_uri);
                    }
                    if theme::small_button(ui, "Copier").clicked() {
                        ctx.copy_text(dc.user_code.clone());
                    }
                    if theme::small_button(ui, "Annuler").clicked() {
                        self.s.lock().unwrap().cancel = true;
                    }
                });
            });
        } else if ms_ok {
            let a = account.clone().unwrap();
            ui.horizontal(|ui| {
                theme::medallion(ui, &a.name.chars().next().unwrap_or('?').to_uppercase().to_string(), theme::RED);
                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    ui.label(RichText::new(&a.name).font(theme::bold_font(19.0)));
                    ui.add_space(-8.0);
                    ui.label(RichText::new("Minecraft Java · connecté").size(14.0).color(theme::OK));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(!busy, egui::Button::new(RichText::new("Changer").size(14.0))).clicked() {
                        auth::forget_account();
                        self.s.lock().unwrap().account = None;
                    }
                });
            });
        } else {
            let b = egui::Button::new(RichText::new("Se connecter avec Microsoft").font(theme::bold_font(17.0)))
                .fill(Color32::from_rgb(36, 36, 40))
                .stroke(Stroke::new(1.0_f32, theme::GOLD_DIM))
                .min_size(Vec2::new(ui.available_width(), 40.0));
            if ui.add_enabled(!busy, b).clicked() {
                self.microsoft_login(ctx);
            }
            if !config::ms_client_id_configured() {
                ui.label(RichText::new("Connexion Microsoft pas encore activée par le staff.").size(14.0).color(theme::ERR));
            } else {
                ui.label(RichText::new("Minecraft Java requis (achat ou Game Pass PC).").size(14.0).color(theme::MUTED));
            }
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("— ou —").size(14.0).color(theme::MUTED));
            });
            let b = egui::Button::new(RichText::new("Installer Citizen sur mon launcher").font(theme::bold_font(16.0)))
                .fill(Color32::from_rgba_unmultiplied(70, 52, 22, 200))
                .stroke(Stroke::new(1.0_f32, theme::GOLD_DIM))
                .min_size(Vec2::new(ui.available_width(), 36.0));
            if ui.add(b).on_hover_text("Launcher officiel, Prism, CurseForge, Modrinth… sans te connecter ici").clicked() {
                self.chooser = Some(install_ui::Chooser::new(false));
            }
        }
        ui.add_space(6.0);

        // Compte Citizen
        theme::section(ui, "Compte Citizen");
        if citizen_ok {
            let a = account.clone().unwrap();
            ui.horizontal(|ui| {
                theme::medallion(ui, &a.citizen_pseudo.chars().next().unwrap_or('?').to_uppercase().to_string(), Color32::from_rgb(70, 52, 22));
                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    ui.label(RichText::new(&a.citizen_pseudo).font(theme::bold_font(19.0)));
                    ui.add_space(-8.0);
                    ui.label(RichText::new("Citoyen du royaume · relié").size(14.0).color(theme::OK));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(!busy, egui::Button::new(RichText::new("Quitter").size(14.0))).clicked() {
                        let mut g = self.s.lock().unwrap();
                        if let Some(a) = g.account.as_mut() {
                            a.citizen_token.clear();
                            a.citizen_pseudo.clear();
                            let _ = auth::save_account(a);
                        }
                    }
                });
            });
        } else {
            ui.add_enabled_ui(ms_ok && !busy, |ui| {
                let w = ui.available_width();
                ui.add(egui::TextEdit::singleline(&mut self.login).hint_text("Pseudo ou e-mail").desired_width(w).margin(Vec2::new(8.0, 6.0)));
                let pw = ui.add(
                    egui::TextEdit::singleline(&mut self.password)
                        .password(true)
                        .hint_text("Mot de passe")
                        .desired_width(w)
                        .margin(Vec2::new(8.0, 6.0)),
                );
                let enter = pw.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Se connecter").font(theme::bold_font(16.0))).clicked() || enter {
                        self.citizen_login(ctx);
                        self.password.clear();
                    }
                    if ui.link(RichText::new("Créer un compte").size(15.0)).clicked() {
                        let _ = open::that(config::REGISTER_URL);
                    }
                });
            });
            if !ms_ok {
                ui.label(RichText::new("Connecte d'abord ton compte Minecraft.").size(14.0).color(theme::MUTED));
            }
        }

        // Bas du panneau : Jouer + état + outils
        let bottom_h = 150.0;
        let free = ui.available_height() - bottom_h;
        if free > 0.0 {
            ui.add_space(free);
        }
        let p = self.progress.snapshot();
        if busy && device.is_none() {
            theme::progress(ui, &p);
        } else if let Some(e) = &error {
            ui.label(RichText::new(e).size(14.0).color(theme::ERR));
        } else if let Some(i) = &info {
            ui.label(RichText::new(i).size(15.0).color(theme::OK));
        } else {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(format!("Minecraft {}  ·  NeoForge {}", config::MC_VERSION, config::NEOFORGE_VERSION)).size(14.0).color(theme::MUTED));
            });
        }
        let can_play = ms_ok && (citizen_ok || !config::REQUIRE_CITIZEN_ACCOUNT) && !busy && !running;
        let label = if running { "EN JEU" } else if busy { "PRÉPARATION…" } else { "JOUER" };
        if theme::big_button(ui, label, can_play).clicked() {
            save_settings(&self.settings);
            self.play(ctx);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if theme::small_button(ui, "⚙ Réglages").clicked() {
                self.show_settings = !self.show_settings;
            }
            if theme::small_button(ui, "📦 Mon launcher").clicked() {
                self.chooser = Some(install_ui::Chooser::new(false));
            }
            if theme::small_button(ui, "🗁").on_hover_text("Dossier du jeu").clicked() {
                let _ = std::fs::create_dir_all(config::game_dir());
                let _ = open::that(config::game_dir());
            }
            if theme::small_button(ui, "🌐").on_hover_text("Site citizenrp.fr").clicked() {
                let _ = open::that(config::SITE_URL);
            }
        });
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_settings;
        let p = self.progress.snapshot();
        egui::Window::new(RichText::new("Réglages").font(theme::title_font(18.0)).color(theme::GOLD))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(380.0)
            .show(ctx, |ui| {
                theme::section(ui, "Mémoire allouée");
                if ui
                    .add(egui::Slider::new(&mut self.settings.ram_mb, 2048..=16384).step_by(512.0).custom_formatter(|v, _| format!("{:.1} Go", v / 1024.0)))
                    .changed()
                {
                    save_settings(&self.settings);
                }
                ui.label(RichText::new("6 Go conseillés. Ne dépasse pas la moitié de la RAM de ton PC.").size(14.0).color(theme::MUTED));
                ui.add_space(4.0);
                if ui.checkbox(&mut self.settings.close_on_launch, "Réduire le launcher quand le jeu démarre").changed() {
                    save_settings(&self.settings);
                }
                ui.checkbox(&mut self.show_log, "Afficher le journal technique");
                if self.show_log {
                    egui::ScrollArea::vertical().max_height(160.0).stick_to_bottom(true).show(ui, |ui| {
                        for l in &p.log {
                            ui.label(RichText::new(l).monospace().size(11.0));
                        }
                    });
                }
            });
        self.show_settings = open;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let (busy, close_now) = {
            let g = self.s.lock().unwrap();
            (g.busy, g.close_now)
        };
        if close_now {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            self.s.lock().unwrap().close_now = false;
        }
        if busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }

        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BG)).show(ctx, |ui| {
            let full = ui.max_rect();
            let painter = ui.painter().clone();
            if let Some(t) = &self.fond {
                theme::paint_cover(&painter, t, full);
            }
            // Assombrit le haut pour lire le titre.
            theme::gradient(&painter, Rect::from_min_max(full.min, Pos2::new(full.right(), full.top() + 220.0)), Color32::from_black_alpha(150), Color32::TRANSPARENT);

            let panel = Rect::from_min_max(Pos2::new(full.right() - PANEL_W, full.top()), full.max);
            let hero = Rect::from_min_max(full.min, Pos2::new(panel.left(), full.bottom()));
            // Fondu entre l'illustration et le panneau
            theme::hgradient(&painter, Rect::from_min_max(Pos2::new(panel.left() - 120.0, full.top()), Pos2::new(panel.left(), full.bottom())), Color32::TRANSPARENT, Color32::from_rgba_unmultiplied(12, 9, 7, 200));
            painter.rect_filled(panel, 0.0, Color32::from_rgba_unmultiplied(12, 9, 7, 236));
            painter.line_segment([panel.left_top(), panel.left_bottom()], Stroke::new(1.0_f32, theme::GOLD_DIM));
            painter.line_segment(
                [panel.left_top() + Vec2::new(4.0, 0.0), panel.left_bottom() + Vec2::new(4.0, 0.0)],
                Stroke::new(1.0_f32, theme::GOLD_DIM.gamma_multiply(0.4)),
            );

            self.hero(ui, hero);
            let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink2(Vec2::new(28.0, 20.0))));
            self.panel(&mut pui, ctx);
        });
        if self.show_settings {
            self.settings_window(ctx);
        }
        if let Some(ch) = self.chooser.as_mut() {
            let mut open = true;
            egui::Window::new(egui::RichText::new("Installer sur mon launcher").font(theme::title_font(18.0)).color(theme::GOLD))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size([560.0, 0.0])
                .show(ctx, |ui| ch.ui(ui, ctx, 300.0));
            if !open && !ch.busy() {
                self.chooser = None;
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Citizen")
        .with_inner_size([980.0, 620.0])
        .with_min_inner_size([900.0, 580.0]);
    if let Some(icon) = theme::load_icon() {
        vp = vp.with_icon(icon);
    }
    eframe::run_native(
        "Citizen",
        eframe::NativeOptions { viewport: vp, ..Default::default() },
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
