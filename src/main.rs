/// Text in the selected language: t!(polish, english, args...).
macro_rules! t {
    ($pl:literal, $en:literal $(, $a:expr)*) => {
        if crate::polish() { format!($pl $(, $a)*) } else { format!($en $(, $a)*) }
    };
}

mod gui;
mod steam;
mod tile;
mod tray;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Child, Command, Stdio};
use std::{env, fs, thread, time::Duration};
use steam::{Game, Web};

static POLISH: AtomicBool = AtomicBool::new(false);

pub fn polish() -> bool {
    POLISH.load(Ordering::SeqCst)
}

pub fn set_language(code: &str) {
    POLISH.store(code == "pl", Ordering::SeqCst);
}

const MAX_PARALLEL: usize = 30;

/// Time of the next check (for the GUI countdown).
pub static FINISHED: AtomicBool = AtomicBool::new(false);
/// Status for the GUI: (number of games, cards left).
pub static TOTAL: Mutex<Option<(usize, u32)>> = Mutex::new(None);
/// All games with cards left to drop (game list window).
pub static ALL: Mutex<Vec<(u32, String, Option<u32>)>> = Mutex::new(Vec::new());
/// Running games: (AppID, name, cards; None = unknown).
pub static RUNNING: Mutex<Vec<(u32, String, Option<u32>)>> = Mutex::new(Vec::new());
/// The GUI shows status in a panel, so it doesn't go to the log.
pub static GUI: AtomicBool = AtomicBool::new(false);

fn info(log: Log, line: String) {
    if !GUI.load(Ordering::SeqCst) {
        log(line);
    }
}

fn row(g: &Game) -> (u32, String, Option<u32>) {
    match g.name.as_str() {
        "whitelist" => (g.id, format!("AppID {}", g.id), None),
        name => (g.id, name.to_string(), Some(g.cards)),
    }
}

pub static NEXT_CHECK: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub steam_login_secure: String,
    pub sessionid: String,
    pub steam_parental: String,
    pub blacklist: Vec<u32>,
    pub whitelist: Vec<u32>,
    pub sort: String,
    pub one_at_a_time: bool,
    pub only_played: bool,
    pub keep_open: bool,
    pub language: String,
    pub theme: String,
    pub minimize_to_tray: bool,
    /// Fast Mode (Step 1 / Step 2)
    pub fast_drop: bool,
    /// Wait 3 hours instead of 5 minutes in Step 1 (for newer/refunded accounts)
    pub fast_drop_3h: bool,
}

/// Process posing as the game; dies together with its parent.
struct Idler(Child);

impl Idler {
    fn start(id: u32) -> Result<Self> {
        let child = Command::new(env::current_exe()?)
            .args(["--idle", &id.to_string()])
            .stdout(Stdio::null())
            .spawn()?;
        Ok(Self(child))
    }
}

impl Drop for Idler {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn idle(id: u32) -> Result<()> {
    // SAFETY: with this argument prctl only sets the parent-death signal
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) };
    let (_client, single) = steamworks::Client::init_app(id)
        .context(t!("Steam API: czy klient Steam działa i posiadasz tę grę?", "Steam API: is Steam running and do you own this game?"))?;
    loop {
        single.run_callbacks();
        thread::sleep(Duration::from_secs(1));
    }
}

pub enum Cmd {
    Stop,
    Skip,
}

type Log<'a> = &'a dyn Fn(String);

pub fn config_path() -> String {
    format!("{}/.config/idle-master-rs/config.toml", env::var("HOME").unwrap_or_default())
}

pub fn load(path: &str) -> Result<Config> {
    let text = fs::read_to_string(path).with_context(|| t!("brak pliku {path}", "missing file {path}"))?;
    let mut c: Config = toml::from_str(&text).context(t!("błąd w konfiguracji", "invalid configuration"))?;
    // older versions were Polish only: existing users stay on Polish
    if c.language.is_empty() {
        c.language = if c.steam_login_secure.is_empty() { "en" } else { "pl" }.into();
    }
    Ok(c)
}

/// Saved with mode 600, because the file contains cookies.
pub fn save(path: &str, c: &Config) -> Result<()> {
    if let Some(dir) = std::path::Path::new(path).parent() {
        fs::create_dir_all(dir)?;
    }
    let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    f.write_all(toml::to_string(c)?.as_bytes())?;
    Ok(())
}

fn start_all(games: &[Game], log: Log) -> Result<Vec<Idler>> {
    let mut idlers = Vec::new();
    for g in games {
        info(log, t!("▶ {} ({}): kart {}, godzin {}", "▶ {} ({}): cards {}, hours {}", g.name, g.id, g.cards, g.hours));
        idlers.push(Idler::start(g.id)?);
    }
    thread::sleep(Duration::from_secs(5));
    for i in &mut idlers {
        if i.0.try_wait()?.is_some() {
            bail!(t!("proces gry zakończył się od razu, czy Steam jest uruchomiony?", "the game process exited at once, is Steam running?"));
        }
    }
    *RUNNING.lock().unwrap() = games.iter().map(row).collect();
    Ok(idlers)
}

/// Waits for a given duration; None means the time is up.
fn wait_duration(wait: Duration, rx: &Receiver<Cmd>) -> Option<Cmd> {
    *NEXT_CHECK.lock().unwrap() = Some(Instant::now() + wait);
    let received = rx.recv_timeout(wait);
    *NEXT_CHECK.lock().unwrap() = None;
    match received {
        Ok(c) => Some(c),
        Err(RecvTimeoutError::Timeout) => None,
        Err(RecvTimeoutError::Disconnected) => Some(Cmd::Stop),
    }
}

/// Waits; None means the time is up.
fn minutes(m: u64, rx: &Receiver<Cmd>, log: Log) -> Option<Cmd> {
    info(log, t!("  następne sprawdzenie za {m} min", "  next check in {m} min"));
    wait_duration(Duration::from_secs(m * 60), rx)
}

/// Waits; None means the time is up.
fn seconds(s: u64, rx: &Receiver<Cmd>) -> Option<Cmd> {
    wait_duration(Duration::from_secs(s), rx)
}

fn fetch_games(web: &Web, c: &Config, skipped: &[u32], log: Log, rx: &Receiver<Cmd>) -> Result<Option<Vec<Game>>> {
    let mut tries = 0;
    let mut games = loop {
        match web.games() {
            Ok(g) => break g,
            Err(e) if tries < 18 => {
                tries += 1;
                log(t!("Błąd odczytu odznak, ponowię za 10 s: {e:#}", "Could not read badges, retrying in 10 s: {e:#}"));
                if let Ok(Cmd::Stop) = rx.recv_timeout(Duration::from_secs(10)) {
                    return Ok(None);
                }
            }
            Err(e) => return Err(e),
        }
    };
    games.retain(|g| !c.blacklist.contains(&g.id) && !skipped.contains(&g.id) && ![368020, 335590].contains(&g.id));
    games.retain(|g| !c.only_played || g.hours > 0.0);
    match c.sort.as_str() {
        "mostcards" => games.sort_by_key(|g| std::cmp::Reverse(g.cards)),
        "leastcards" => games.sort_by_key(|g| g.cards),
        _ => {}
    }
    Ok(Some(games))
}

fn run_fast_drop(c: &Config, web: &Web, log: Log, rx: &Receiver<Cmd>) -> Result<()> {
    let mut skipped = Vec::new();
    let mut step: u32 = 1;

    loop {
        let Some(games) = fetch_games(web, c, &skipped, log, rx)? else {
            return Ok(());
        };
        if games.is_empty() {
            log(t!("Koniec, nie ma więcej dropów.", "Done, no more card drops."));
            FINISHED.store(skipped.is_empty(), Ordering::SeqCst);
            return Ok(());
        }

        let total: u32 = games.iter().map(|g| g.cards).sum();
        *ALL.lock().unwrap() = games.iter().map(row).collect();
        *TOTAL.lock().unwrap() = Some((games.len(), total));
        info(log, t!("Gier: {}, kart do zdobycia: {total}", "Games: {}, cards left: {total}", games.len()));

        let batch: Vec<Game> = games.iter().take(MAX_PARALLEL).cloned().collect();
        let wait_mins = if step == 1 {
            if c.fast_drop_3h { 180 } else { 5 }
        } else {
            30
        };

        // 1. Idle all games simultaneously
        log(t!(
            "Tryb szybki (Krok {step}): idlowanie wszystkich gier ({}) przez {wait_mins} min…",
            "Fast Mode (Step {step}): idling all games ({}) for {wait_mins} min…",
            batch.len()
        ));
        {
            let _running = start_all(&batch, log)?;
            match minutes(wait_mins, rx, log) {
                Some(Cmd::Stop) => return Ok(()),
                Some(Cmd::Skip) => {
                    skipped.extend(batch.iter().map(|g| g.id));
                    continue;
                }
                None => {}
            }
            // _running drops here -> Stop Idler
        }
        RUNNING.lock().unwrap().clear();

        // 2. Stop Idler, wait 1 minute
        log(t!(
            "Tryb szybki (Krok {step}): zatrzymano idler, oczekiwanie 1 min…",
            "Fast Mode (Step {step}): stopped idler, waiting 1 min…"
        ));
        if let Some(Cmd::Stop) = seconds(60, rx) {
            return Ok(());
        }

        // 3. Idle games individually for ~10 seconds each to trigger card drops
        log(t!(
            "Tryb szybki (Krok {step}): idlowanie pojedynczych gier po ~10 s…",
            "Fast Mode (Step {step}): idling games individually for ~10 s each…"
        ));
        for g in &batch {
            let idler = Idler::start(g.id)?;
            *RUNNING.lock().unwrap() = vec![row(g)];
            info(log, t!("  ▶ {} ({}): 10 s", "  ▶ {} ({}): 10 s", g.name, g.id));
            let cmd = seconds(10, rx);
            drop(idler);
            match cmd {
                Some(Cmd::Stop) => return Ok(()),
                Some(Cmd::Skip) => skipped.push(g.id),
                None => {}
            }
        }
        RUNNING.lock().unwrap().clear();

        // Switch back to Step 2 (Idle all for 30 min) and repeat until all cards drop
        step = 2;
    }
}

pub fn run(c: &Config, log: Log, rx: &Receiver<Cmd>) -> Result<()> {
    if !c.whitelist.is_empty() {
        let games: Vec<Game> = c.whitelist.iter().take(MAX_PARALLEL)
            .map(|&id| Game { id, name: "whitelist".into(), cards: 0, hours: 0.0 })
            .collect();
        let _running = start_all(&games, log)?;
        log(t!("Tryb whitelist: idluję do zatrzymania.", "Whitelist mode: idling until stopped."));
        while let Ok(Cmd::Skip) = rx.recv() {}
        return Ok(());
    }
    let web = Web::new(c)?;
    if c.fast_drop {
        return run_fast_drop(c, &web, log, rx);
    }

    let mut skipped = Vec::new();
    loop {
        let Some(mut games) = fetch_games(&web, c, &skipped, log, rx)? else {
            return Ok(());
        };
        if games.is_empty() {
            log(t!("Koniec, nie ma więcej dropów.", "Done, no more card drops."));
            // skipped games may still have cards
            FINISHED.store(skipped.is_empty(), Ordering::SeqCst);
            return Ok(());
        }
        let total: u32 = games.iter().map(|g| g.cards).sum();
        *ALL.lock().unwrap() = games.iter().map(row).collect();
        *TOTAL.lock().unwrap() = Some((games.len(), total));
        info(log, t!("Gier: {}, kart do zdobycia: {total}", "Games: {}, cards left: {total}", games.len()));

        // Games under 2 h are idled in parallel, the rest one at a time
        let fresh: Vec<Game> = games.iter().filter(|g| g.hours < 2.0)
            .take(MAX_PARALLEL).cloned().collect();
        if !c.one_at_a_time && fresh.len() >= 2 {
            let _running = start_all(&fresh, log)?;
            match minutes(6, rx, log) {
                Some(Cmd::Stop) => return Ok(()),
                Some(Cmd::Skip) => skipped.extend(fresh.iter().map(|g| g.id)),
                None => {}
            }
            continue; // a drop = stop and read the badges again
        }

        let count = games.len();
        let mut game = games.remove(0);
        let others = total - game.cards;
        let _running = start_all(std::slice::from_ref(&game), log)?;
        while game.cards > 0 {
            match minutes(if game.cards == 1 { 5 } else { 15 }, rx, log) {
                Some(Cmd::Stop) => return Ok(()),
                Some(Cmd::Skip) => {
                    skipped.push(game.id);
                    break;
                }
                None => {}
            }
            match web.refresh(&mut game) {
                Ok(()) => {
                    let left = count - usize::from(game.cards == 0);
                    *TOTAL.lock().unwrap() = Some((left, others + game.cards));
                    *RUNNING.lock().unwrap() = vec![row(&game)];
                    let current = Some(&game).filter(|g| g.cards > 0);
                    *ALL.lock().unwrap() = current.into_iter().chain(&games).map(row).collect();
                    info(log, t!("  {}: zostało kart {}", "  {}: cards left {}", game.name, game.cards));
                }
                Err(e) => log(t!("  błąd sprawdzania, ponowię: {e:#}", "  check failed, will retry: {e:#}")),
            }
        }
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    if let [flag, id] = args.as_slice() {
        if flag == "--idle" {
            return idle(id.parse()?);
        }
    }
    if args.first().map(String::as_str) != Some("--cli") {
        // Force XWayland before initializing eframe/winit when minimize_to_tray is enabled.
        if let Ok(cfg) = load(&config_path()) {
            if cfg.minimize_to_tray && env::var_os("DISPLAY").is_some() {
                env::remove_var("WAYLAND_DISPLAY");
                env::remove_var("WAYLAND_SOCKET");
            }
        }
        return gui::start();
    }
    let path = args.get(1).cloned().unwrap_or_else(config_path);
    let (_tx, rx) = channel();
    let config = load(&path)?;
    set_language(&config.language);
    run(&config, &|s| println!("{s}"), &rx)
}
