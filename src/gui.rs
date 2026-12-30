use crate::{config_path, load, run, save, Cmd, Config, NEXT_CHECK, RUNNING, TOTAL, GUI, set_language, ALL};
use crate::tile::Tile;
use std::time::{Duration, Instant};
use eframe::egui;
use std::sync::atomic::Ordering;
use crate::FINISHED;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

const MARGIN: f32 = 10.0;
const WIDTH: f32 = crate::tile::WIDTH + 2.0 * MARGIN;
const HEIGHT: f32 = 460.0;
/// 215 px artwork + title above it; the table takes exactly the same space.
const TILE_PANEL: f32 = 240.0 + 2.0 * MARGIN;

struct App {
    cfg: Config,
    blacklist: String,
    whitelist: String,
    log: Vec<String>,
    worker: Option<(Sender<Cmd>, Receiver<String>)>,
    stopping: bool,
    tile: Tile,
    /// Config as it was when the settings window was opened.
    settings: Option<Config>,
    show_games: bool,
    tray: Option<crate::tray::Handle>,
    was_minimized: bool,
    hide_at: Option<Instant>,
}

fn join(v: &[u32]) -> String {
    v.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
}

fn split(s: &str) -> Vec<u32> {
    s.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
}

impl App {
    fn start(&mut self, ctx: egui::Context) {
        self.cfg.blacklist = split(&self.blacklist);
        self.cfg.whitelist = split(&self.whitelist);
        if let Err(e) = save(&config_path(), &self.cfg) {
            self.log.push(t!("Nie zapisano ustawień: {e:#}", "Settings not saved: {e:#}"));
        }
        *TOTAL.lock().unwrap() = None;
        ALL.lock().unwrap().clear();
        self.log.clear();
        RUNNING.lock().unwrap().clear();
        let (cmd_tx, cmd_rx) = channel();
        let (log_tx, log_rx) = channel();
        let cfg = self.cfg.clone();
        thread::spawn(move || {
            let repaint = ctx.clone();
            let log = move |s: String| {
                let _ = log_tx.send(s);
                repaint.request_repaint();
            };
            match run(&cfg, &log, &cmd_rx) {
                Ok(()) => {
                    log(t!("Zatrzymano / zakończono.", "Stopped / finished."));
                    // close only if it was not the user who stopped it
                    if !cfg.keep_open && FINISHED.swap(false, Ordering::SeqCst) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Err(e) => log(t!("Błąd: {e:#}", "Error: {e:#}")),
            }
        });
        self.worker = Some((cmd_tx, log_rx));
        self.stopping = false;
    }

    fn poll(&mut self) {
        let Some((_, rx)) = &self.worker else { return };
        loop {
            match rx.try_recv() {
                Ok(line) => self.log.push(line),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.worker = None;
                    break;
                }
            }
        }
        let extra = self.log.len().saturating_sub(500);
        self.log.drain(..extra);
    }
}

impl App {
    /// Hides the window when it gets minimized, if the tray icon could be created.
    fn minimize_to_tray(&mut self, ctx: &egui::Context, window: &eframe::Frame) {
        if crate::tray::take_restored() {
            self.was_minimized = false;
            self.hide_at = None;
        }
        if !self.cfg.minimize_to_tray {
            self.hide_at = None;
            self.was_minimized = false;
            return;
        }
        // a minimized window gets no events, so wake up to notice it
        ctx.request_repaint_after(Duration::from_millis(250));
        let minimized = ctx.input(|i| i.viewport().minimized) == Some(true);

        if minimized && !self.was_minimized {
            if self.tray.is_none() {
                match crate::tray::spawn(ctx.clone()) {
                    Ok(handle) => self.tray = Some(handle),
                    Err(e) => self.log.push(t!("Brak traya: {e}", "No system tray: {e}")),
                }
            }
            if self.tray.is_some() {
                // give the window manager time to finish minimizing
                self.hide_at = Some(Instant::now() + Duration::from_millis(400));
            }
        } else if !minimized {
            // Cancel pending hide if the user restored the window before the delay elapsed.
            self.hide_at = None;
        }

        if self.hide_at.is_some_and(|t| Instant::now() >= t) {
            self.hide_at = None;
            if minimized {
                // Let x11rb handle hiding exclusively so winit's async Visible(false)
                // does not race with KWin's taskbar state.
                if let Err(e) = crate::tray::withdraw(window) {
                    self.log.push(t!("Nie ukryto okna: {e}", "Could not hide the window: {e}"));
                }
            }
        }
        self.was_minimized = minimized;
    }

    fn games_window(&mut self, ctx: &egui::Context) {
        if !self.show_games {
            return;
        }
        let viewport = egui::ViewportBuilder::default()
            .with_title(t!("Lista gier", "Game list"))
            .with_icon(icon())
            .with_inner_size([WIDTH, 420.0]);
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("games"), viewport, |ctx, _| {
            let frame = egui::Frame::central_panel(&ctx.style()).inner_margin(MARGIN);
            egui::CentralPanel::default().frame(frame).show(ctx, |ui| table(ui, &ALL.lock().unwrap()));
            if ctx.input(|i| i.viewport().close_requested()) {
                self.show_games = false;
            }
        });
    }

    fn settings_window(&mut self, ctx: &egui::Context, running: bool) {
        let Some(before) = self.settings.clone() else { return };
        let viewport = egui::ViewportBuilder::default()
            .with_title(t!("Ustawienia", "Settings"))
            .with_icon(icon())
            .with_inner_size([WIDTH, 275.0])
            .with_resizable(false);
        let mut close = false;
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("settings"), viewport, |ctx, _| {
            let frame = egui::Frame::central_panel(&ctx.style()).inner_margin(MARGIN);
            egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(t!("Język:", "Language:"));
                    ui.radio_value(&mut self.cfg.language, "en".into(), "English");
                    ui.radio_value(&mut self.cfg.language, "pl".into(), "Polski");
                });
                set_language(&self.cfg.language);
                ui.horizontal(|ui| {
                    ui.label(t!("Motyw:", "Theme:"));
                    ui.radio_value(&mut self.cfg.theme, "light".into(), t!("jasny", "light"));
                    ui.radio_value(&mut self.cfg.theme, "dark".into(), t!("ciemny", "dark"));
                });
                ui.checkbox(&mut self.cfg.minimize_to_tray, t!("Minimalizuj do traya", "Minimize to tray"));
                ui.small(t!("Na Waylandzie działa po ponownym uruchomieniu programu.", "On Wayland, takes effect after restarting the program."));
                ui.separator();
                ui.add_enabled_ui(!running, |ui| {
                    egui::Grid::new("g").num_columns(2).show(ui, |ui| {
                        for (label, value, secret) in [
                            ("steamLoginSecure".to_string(), &mut self.cfg.steam_login_secure, true),
                            (t!("sessionid (opcjonalne)", "sessionid (optional)"), &mut self.cfg.sessionid, true),
                            (t!("steamparental (opcjonalne)", "steamparental (optional)"), &mut self.cfg.steam_parental, true),
                            (t!("Blacklista (AppID)", "Blacklist (AppID)"), &mut self.blacklist, false),
                            (t!("Whitelista (AppID)", "Whitelist (AppID)"), &mut self.whitelist, false),
                        ] {
                            ui.label(label);
                            ui.add(egui::TextEdit::singleline(value).password(secret).desired_width(250.0));
                            ui.end_row();
                        }
                    });
                });
            });
            close = ctx.input(|i| i.viewport().close_requested());
        });
        if close {
            self.settings = None;
            self.cfg.blacklist = split(&self.blacklist);
            self.cfg.whitelist = split(&self.whitelist);
            // save only after a change, so a file that failed to load isn't overwritten
            if self.cfg != before {
                if let Err(e) = save(&config_path(), &self.cfg) {
                    self.log.push(t!("Nie zapisano ustawień: {e:#}", "Settings not saved: {e:#}"));
                }
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, window: &mut eframe::Frame) {
        self.poll();
        self.minimize_to_tray(ctx, window);
        ctx.set_theme(if self.cfg.theme == "light" { egui::Theme::Light } else { egui::Theme::Dark });
        let frame = egui::Frame::central_panel(&ctx.style()).inner_margin(MARGIN);
        let running = self.worker.is_some();
        if running {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        egui::TopBottomPanel::top("settings").frame(frame).show(ctx, |ui| {
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal(|ui| {
                    ui.label(t!("Sortuj:", "Sort:"));
                    ui.radio_value(&mut self.cfg.sort, String::new(), t!("domyślnie", "default"));
                    ui.radio_value(&mut self.cfg.sort, "mostcards".into(), t!("najwięcej kart", "most cards"));
                    ui.radio_value(&mut self.cfg.sort, "leastcards".into(), t!("najmniej kart", "fewest cards"));
                });
                ui.checkbox(&mut self.cfg.one_at_a_time, t!("Tylko jedna gra naraz", "Only one game at a time"));
                ui.checkbox(&mut self.cfg.only_played, t!("Tylko gry już uruchamiane", "Only games already played"));
                ui.checkbox(&mut self.cfg.keep_open, t!("Nie zamykaj po zebraniu wszystkich kart", "Keep open after all cards are collected"));
                ui.checkbox(&mut self.cfg.fast_drop, t!("Tryb szybki", "Fast Mode"));
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.add_visible(
                        self.cfg.fast_drop,
                        egui::Checkbox::new(
                            &mut self.cfg.fast_drop_3h,
                            t!(
                                "Alternatywny 1-szy krok: czekaj 3 godziny zamiast 5 min (nowe konta/zwroty)",
                                "Alternative 1st step: wait 3 hours instead of 5 min (new accounts/refunds)"
                            ),
                        ),
                    );
                });
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(!running, egui::Button::new("▶ Start")).clicked() {
                    self.start(ctx.clone());
                }
                if let Some((tx, _)) = &self.worker {
                    if ui.add_enabled(!self.stopping, egui::Button::new("■ Stop")).clicked() {
                        let _ = tx.send(Cmd::Stop);
                        self.stopping = true;
                    }
                    if ui.add_enabled(!self.stopping, egui::Button::new(t!("⏭ Pomiń", "⏭ Skip"))).clicked() {
                        let _ = tx.send(Cmd::Skip);
                    }
                }
                if ui.button("⚙").on_hover_text(t!("Ustawienia", "Settings")).clicked() && self.settings.is_none() {
                    self.settings = Some(self.cfg.clone());
                }
                if running {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match *NEXT_CHECK.lock().unwrap() {
                            Some(t) => {
                                let s = t.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64;
                                ui.label(t!("Następne sprawdzenie za {:02}:{:02}", "Next check in {:02}:{:02}", s / 60, s % 60));
                            }
                            None => {
                                ui.label(t!("Sprawdzam…", "Checking…"));
                            }
                        }
                    });
                }
            });
        });
        if running {
            let games = RUNNING.lock().unwrap().clone();
            if !games.is_empty() {
                egui::TopBottomPanel::top("tile").frame(frame).exact_height(TILE_PANEL).show(ctx, |ui| match games.as_slice() {
                    [(id, name, cards)] => {
                        ui.vertical_centered(|ui| {
                            match cards {
                                Some(n) => ui.strong(t!("{name} (kart: {n})", "{name} (cards: {n})")),
                                None => ui.strong(name),
                            };
                            self.tile.show(ui, *id);
                        });
                    }
                    _ => table(ui, &games),
                });
            } else if self.cfg.fast_drop {
                egui::TopBottomPanel::top("tile").frame(frame).exact_height(TILE_PANEL).show(ctx, |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.heading(t!("Tryb szybki", "Fast Mode"));
                    });
                });
            }
        }
        self.settings_window(ctx, running);
        self.games_window(ctx);
        // always visible, so an error doesn't disappear after stopping
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if let (true, Some((games, cards))) = (running, *TOTAL.lock().unwrap()) {
                    if ui.link(t!("Gier: {games}, kart do zdobycia: {cards}", "Games: {games}, cards left: {cards}")).clicked() {
                        self.show_games = true;
                    }
                }
                if let Some(message) = self.log.last() {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        ui.add(egui::Label::new(message).truncate()).on_hover_text(message);
                    });
                }
            });
        });
    }
}

/// Table row: name on the left, card count on the right.
fn line(ui: &mut egui::Ui, name: egui::RichText, cards: egui::RichText) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(cards);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(name).truncate());
            });
        });
    });
}

fn table(ui: &mut egui::Ui, games: &[(u32, String, Option<u32>)]) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    line(ui, egui::RichText::new(t!("Gra", "Game")).strong(), egui::RichText::new(t!("Karty", "Cards")).strong());
    ui.separator();
    egui::ScrollArea::vertical().id_salt("games").auto_shrink(false).show(ui, |ui| {
        for (_, name, cards) in games {
            let cards = cards.map_or("—".to_string(), |n| n.to_string());
            line(ui, name.into(), cards.into());
        }
    });
}

/// Stronger text contrast than egui's default.
fn text_colors(ctx: &egui::Context) {
    // grays: labels, buttons, hovered, strong and pressed
    for (theme, [label, button, hover, strong]) in [
        (egui::Theme::Dark, [225, 235, 248, 255]),
        (egui::Theme::Light, [25, 20, 10, 0]),
    ] {
        ctx.style_mut_of(theme, |style| {
            let w = &mut style.visuals.widgets;
            w.noninteractive.fg_stroke.color = egui::Color32::from_gray(label);
            w.inactive.fg_stroke.color = egui::Color32::from_gray(button);
            w.hovered.fg_stroke.color = egui::Color32::from_gray(hover);
            w.open.fg_stroke.color = egui::Color32::from_gray(hover);
            w.active.fg_stroke.color = egui::Color32::from_gray(strong);
        });
    }
}

/// Window icon; needed on X11 / XWayland, where the .desktop file is not enough.
fn icon() -> egui::IconData {
    egui::IconData { rgba: include_bytes!("../assets/icon.rgba").to_vec(), width: 64, height: 64 }
}

pub fn start() -> anyhow::Result<()> {
    GUI.store(true, Ordering::SeqCst);
    let (mut cfg, error) = match load(&config_path()) {
        Ok(c) => (c, None),
        Err(e) => (Config::default(), Some(format!("{e:#}"))),
    };
    if cfg.language.is_empty() {
        cfg.language = "en".into();
    }
    if cfg.theme.is_empty() {
        cfg.theme = "dark".into();
    }
    set_language(&cfg.language);
    let app = App {
        blacklist: join(&cfg.blacklist),
        whitelist: join(&cfg.whitelist),
        cfg,
        log: error.into_iter().collect(),
        worker: None,
        stopping: false,
        tile: Tile::default(),
        settings: None,
        show_games: false,
        tray: None,
        was_minimized: false,
        hide_at: None,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_app_id("idle-master-rs").with_icon(icon()).with_inner_size([WIDTH, HEIGHT])
            .with_min_inner_size([WIDTH, HEIGHT])
            .with_max_inner_size([WIDTH, HEIGHT])
            .with_resizable(false),
        ..Default::default()
    };
    eframe::run_native("Idle Master RS", options, Box::new(|cc| {
        text_colors(&cc.egui_ctx);
        Ok(Box::new(app))
    }))
        .map_err(|e| anyhow::anyhow!(t!("nie można otworzyć okna: {e}", "cannot open window: {e}")))
}
