use anyhow::{bail, Context, Result};
use reqwest::{blocking::Client, header};
use scraper::{ElementRef, Html, Selector};

use crate::Config;

#[derive(Clone)]
pub struct Game {
    pub id: u32,
    pub name: String,
    pub cards: u32,
    pub hours: f32,
}

pub struct Web {
    http: Client,
    profile: String,
}

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("poprawny selektor")
}

fn text(el: ElementRef, s: &str) -> Option<String> {
    el.select(&sel(s)).next().map(|e| e.text().collect())
}

fn number(s: &str) -> Option<f32> {
    let s = s.trim().replace(',', "");
    s.split_whitespace().next()?.parse().ok()
}

impl Web {
    pub fn new(c: &Config) -> Result<Self> {
        let steam_id: String = c.steam_login_secure.chars().take_while(char::is_ascii_digit).collect();
        if steam_id.len() != 17 {
            bail!(t!("steam_login_secure powinno zaczynać się od 17-cyfrowego SteamID", "steamLoginSecure must start with a 17-digit SteamID"));
        }
        let mut cookie = format!("steamLoginSecure={}", c.steam_login_secure);
        if !c.sessionid.is_empty() {
            cookie += &format!("; sessionid={}", c.sessionid);
        }
        if !c.steam_parental.is_empty() {
            cookie += &format!("; steamparental={}", c.steam_parental);
        }
        let mut headers = header::HeaderMap::new();
        let mut value = header::HeaderValue::from_str(&cookie)?;
        value.set_sensitive(true);
        headers.insert(header::COOKIE, value);
        let http = Client::builder()
            .default_headers(headers)
            .user_agent("idle-master-rs/0.1")
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        Ok(Self { http, profile: format!("https://steamcommunity.com/profiles/{steam_id}") })
    }

    fn get(&self, path: &str) -> Result<Html> {
        let url = format!("{}/{path}", self.profile);
        let body = self.http.get(url).send()?.error_for_status()?.text()?;
        if !body.contains("g_steamID = \"") {
            bail!(t!("sesja wygasła lub ciasteczko jest błędne (zaloguj się ponownie)", "session expired or wrong cookie (log in again)"));
        }
        Ok(Html::parse_document(&body))
    }

    /// All games that still have card drops.
    pub fn games(&self) -> Result<Vec<Game>> {
        let mut out = Vec::new();
        let (mut page, mut pages) = (1, 1);
        while page <= pages {
            let doc = self.get(&format!("badges/?p={page}&l=english"))?;
            for a in doc.select(&sel("a.pagelink")) {
                let n = a.value().attr("href").and_then(|h| h.split("p=").nth(1));
                if let Some(n) = n.and_then(|n| n.split('&').next()?.parse().ok()) {
                    pages = pages.max(n);
                }
            }
            // an empty list caused by a changed page layout must not look like "no more cards"
            if page == 1 && doc.select(&sel("div.badge_row")).next().is_none() {
                bail!(t!("nie znaleziono odznak na stronie profilu", "no badges found on the profile page"));
            }
            for row in doc.select(&sel("div.badge_row")) {
                let Some(href) = row.select(&sel("a.badge_row_overlay")).next()
                    .and_then(|a| a.value().attr("href")) else { continue };
                if href.contains("border=1") {
                    continue;
                }
                let Some(id): Option<u32> = href.split("/gamecards/").nth(1)
                    .and_then(|s| s.split('/').next()?.parse().ok()) else { continue };
                let cards = text(row, "span.progress_info_bold")
                    .and_then(|t| number(&t)).unwrap_or(0.0) as u32;
                if cards == 0 {
                    continue;
                }
                let hours = text(row, "div.badge_title_stats_playtime")
                    .and_then(|t| number(&t)).unwrap_or(0.0);
                // the first text node is the game name
                let name = row.select(&sel("div.badge_title")).next()
                    .and_then(|e| e.text().next())
                    .map_or_else(|| id.to_string(), |s| s.trim().to_string());
                out.push(Game { id, name, cards, hours });
            }
            page += 1;
        }
        Ok(out)
    }

    /// Refreshes card count and playtime of one game.
    pub fn refresh(&self, g: &mut Game) -> Result<()> {
        let doc = self.get(&format!("gamecards/{}/?l=english", g.id))?;
        let root = doc.root_element();
        let hours = text(root, "div.badge_title_stats_playtime")
            .context(t!("nieoczekiwany wygląd strony z kartami", "unexpected card page layout"))?;
        g.hours = number(&hours).unwrap_or(0.0);
        g.cards = text(root, "span.progress_info_bold")
            .and_then(|t| number(&t)).unwrap_or(0.0) as u32;
        Ok(())
    }
}
