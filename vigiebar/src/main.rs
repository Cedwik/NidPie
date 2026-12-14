//! NidPieBar — bandeau de prix + icône de la zone de notification, reliés au serveur NidPie.
#![cfg_attr(windows, windows_subsystem = "windows")]

use eframe::egui::{self, Color32, RichText, ViewportBuilder, ViewportCommand, ViewportId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const BG: Color32 = Color32::from_rgb(20, 23, 30);
const DIM: Color32 = Color32::from_rgb(139, 145, 161);
const TXT: Color32 = Color32::from_rgb(236, 238, 243);
const UP: Color32 = Color32::from_rgb(34, 195, 142);
const DOWN: Color32 = Color32::from_rgb(240, 80, 95);
const ACCENT: Color32 = Color32::from_rgb(240, 180, 41);

// ============================================================================ configuration
fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Config {
    #[serde(default)]
    server_url: String,
    /// code d'accès du serveur, ou jeton de session obtenu avec l'identifiant et le mot de passe
    #[serde(default)]
    code: String,
    /// identifiant du compte (vide = connexion par code d'accès)
    #[serde(default)]
    user: String,
    /// Symboles affichés dans le bandeau (vide = les 2 premiers de la liste de suivi)
    #[serde(default)]
    bar_symbols: Vec<String>,
    #[serde(default)]
    bar_pos: Option<[f32; 2]>,
    #[serde(default = "yes")]
    bar_visible: bool,
}

fn config_path() -> std::path::PathBuf {
    let dir = dirs::config_dir().unwrap_or_else(|| ".".into()).join("VigieBar");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.json")
}
fn load_config() -> Config {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Config { bar_visible: true, ..Default::default() })
}
fn save_config(c: &Config) {
    if let Ok(s) = serde_json::to_string_pretty(c) {
        let _ = std::fs::write(config_path(), s);
    }
}

// ============================================================================ données serveur
#[derive(Deserialize, Clone, Default)]
struct Quote {
    price: f64,
    change_pct: f64,
    #[serde(default)]
    currency: String,
}

#[derive(Deserialize, Clone)]
struct WatchItem {
    symbol: String,
    name: String,
    #[serde(default)]
    fav: bool,
}

#[derive(Deserialize, Clone)]
struct Alarm {
    id: String,
    symbol: String,
    name: String,
    price: f64,
    direction: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    pct: Option<f64>,
    active: bool,
    #[serde(default)]
    triggered_at: Option<i64>,
    #[serde(default)]
    triggered_price: Option<f64>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Default)]
struct Shared {
    quotes: HashMap<String, Quote>,
    watch: Vec<WatchItem>,
    alarms: Vec<Alarm>,
    /// vide = tout va bien, sinon message d'erreur
    status: String,
    connected: bool,
    seen: Option<HashSet<String>>,
}

fn agent() -> ureq::Agent {
    use ureq::tls::{TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).build())
        .timeout_global(Some(Duration::from_secs(10)))
        // jamais de http, même au détour d'une redirection : le jeton ne doit pas circuler en clair
        .https_only(true)
        .max_redirects(0)
        .build()
        .new_agent()
}

fn base(c: &Config) -> String {
    let mut u = c.server_url.trim().trim_end_matches('/').to_string();
    if !u.is_empty() && !u.starts_with("http") {
        u = format!("https://{u}");
    }
    u
}

/// Seules les adresses https sont acceptées : le mot de passe et le jeton ne circulent jamais en clair.
fn secure(c: &Config) -> Result<String, String> {
    let b = base(c);
    if b.is_empty() {
        return Err(tr("Serveur non configuré"));
    }
    if !b.to_ascii_lowercase().starts_with("https://") {
        return Err(tr("Adresse non sécurisée : utilisez l'adresse https de NidPie (Réglages)"));
    }
    Ok(b)
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn api(ag: &ureq::Agent, c: &Config, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    let url = format!("{}/api{}", secure(c)?, path);
    let res = match (method, body) {
        ("POST", b) => ag.post(&url).header("X-Vigie-Code", &c.code).send_json(b.unwrap_or(Value::Null)),
        ("DELETE", _) => ag.delete(&url).header("X-Vigie-Code", &c.code).call(),
        _ => ag.get(&url).header("X-Vigie-Code", &c.code).call(),
    };
    match res {
        Ok(mut r) => r.body_mut().read_json::<Value>().map_err(|e| e.to_string()),
        Err(ureq::Error::StatusCode(401)) => Err(tr("Code d'accès refusé").into()),
        Err(ureq::Error::StatusCode(s)) => Err(tr("Erreur serveur {}").replace("{}", &s.to_string())),
        Err(e) => Err(tr("Serveur injoignable ({})").replace("{}", &e.to_string())),
    }
}

/// Connexion par identifiant : le serveur renvoie un jeton de session, gardé à la place du code.
fn login(ag: &ureq::Agent, c: &Config, user: &str, pass: &str) -> Result<String, String> {
    let url = format!("{}/api/account/login", secure(c)?);
    let body = serde_json::json!({ "username": user, "password": pass, "device": "NidPieBar (Windows)" });
    match ag.post(&url).send_json(body) {
        Ok(mut r) => {
            let v = r.body_mut().read_json::<Value>().map_err(|e| e.to_string())?;
            v.get("token").and_then(|t| t.as_str()).filter(|t| t.len() == 64).map(|t| t.to_string()).ok_or_else(|| tr("Réponse inattendue du serveur").to_string())
        }
        Err(ureq::Error::StatusCode(401)) => Err(tr("Identifiant ou mot de passe incorrect").into()),
        Err(ureq::Error::StatusCode(429)) => Err(tr("Trop d'essais : réessayez plus tard").into()),
        Err(ureq::Error::StatusCode(s)) => Err(tr("Erreur serveur {}").replace("{}", &s.to_string())),
        Err(e) => Err(tr("Serveur injoignable ({})").replace("{}", &e.to_string())),
    }
}

fn bar_symbols(c: &Config, sh: &Shared) -> Vec<String> {
    if !c.bar_symbols.is_empty() {
        c.bar_symbols.clone()
    } else if sh.watch.iter().any(|w| w.fav) {
        // par défaut : les favoris du site
        sh.watch.iter().filter(|w| w.fav).take(6).map(|w| w.symbol.clone()).collect()
    } else {
        sh.watch.iter().take(2).map(|w| w.symbol.clone()).collect()
    }
}

fn worker(cfg: Arc<Mutex<Config>>, sh: Arc<Mutex<Shared>>, ctx: egui::Context, wake: Receiver<()>) {
    let ag = agent();
    loop {
        let c = cfg.lock().unwrap().clone();
        if c.server_url.trim().is_empty() {
            sh.lock().unwrap().status = tr("Serveur non configuré").into();
        } else {
            let res = (|| -> Result<(), String> {
                // langue choisie sur le site
                if let Ok(v) = api(&ag, &c, "GET", "/auth/check", None) {
                    EN.store(v["lang"] == "en", std::sync::atomic::Ordering::Relaxed);
                }
                let watch: Vec<WatchItem> = serde_json::from_value(api(&ag, &c, "GET", "/watchlist", None)?).unwrap_or_default();
                let mut syms: Vec<String> = {
                    let mut s = sh.lock().unwrap();
                    s.watch = watch.clone();
                    bar_symbols(&c, &s)
                };
                for w in &watch {
                    if !syms.contains(&w.symbol) {
                        syms.push(w.symbol.clone());
                    }
                }
                let quotes: HashMap<String, Quote> = if syms.is_empty() {
                    HashMap::new()
                } else {
                    serde_json::from_value(api(&ag, &c, "GET", &format!("/quotes?symbols={}", enc(&syms.join(","))), None)?)
                        .unwrap_or_default()
                };
                let al = api(&ag, &c, "GET", "/alarms", None)?;
                let alarms: Vec<Alarm> = serde_json::from_value(al["alarms"].clone()).unwrap_or_default();
                let mut s = sh.lock().unwrap();
                s.quotes.extend(quotes);
                // nouvelles alarmes déclenchées -> notification
                let keys: HashSet<String> =
                    alarms.iter().filter_map(|a| a.triggered_at.map(|t| format!("{}{}", a.id, t))).collect();
                if let Some(seen) = &s.seen {
                    for a in alarms.iter().filter(|a| a.triggered_at.is_some()) {
                        if !seen.contains(&format!("{}{}", a.id, a.triggered_at.unwrap())) {
                            let note = a.note.as_deref().map(|n| format!("\n{n}")).unwrap_or_default();
                            let now = fmt_price(a.triggered_price.unwrap_or(a.price));
                            let body = if a.kind == "pct" {
                                let pct = a.pct.unwrap_or(0.0);
                                if en() {
                                    format!("{} moved more than {pct}% over the period\nCurrent price: {now}{note}", short(&a.symbol))
                                } else {
                                    format!("{} a bougé de plus de {pct} % sur la période\nPrix actuel : {now}{note}", short(&a.symbol))
                                }
                            } else {
                                let verb = match (en(), a.direction == "above") {
                                    (true, true) => "went above",
                                    (true, false) => "fell below",
                                    (false, true) => "a dépassé",
                                    (false, false) => "est passé sous",
                                };
                                let label = if en() { "Current price" } else { "Prix actuel" };
                                format!("{} {verb} {}\n{label} : {now}{note}", short(&a.symbol), fmt_price(a.price))
                            };
                            let title = if en() { "🔔 Alert" } else { "🔔 Alarme" };
                            notify(&format!("{title} {}", short(&a.symbol)), &body);
                        }
                    }
                }
                s.seen = Some(keys);
                s.alarms = alarms;
                Ok(())
            })();
            let mut s = sh.lock().unwrap();
            match res {
                Ok(()) => {
                    s.status.clear();
                    s.connected = true;
                }
                Err(e) => {
                    s.status = e;
                    s.connected = false;
                }
            }
        }
        ctx.request_repaint();
        let _ = wake.recv_timeout(Duration::from_secs(10));
    }
}

fn notify(title: &str, body: &str) {
    let mut n = notify_rust::Notification::new();
    n.appname("NidPieBar").summary(title).body(body);
    #[cfg(windows)]
    n.sound_name("Default");
    let _ = n.show();
}

// ============================================================================ langue
// Langue choisie sur le site (renvoyée par le serveur) : français par défaut.
static EN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn en() -> bool {
    EN.load(std::sync::atomic::Ordering::Relaxed)
}
fn tr(fr: &str) -> String {
    if !en() {
        return fr.to_string();
    }
    match fr {
        "Code d'accès refusé" => "Access code refused",
        "Serveur non configuré" => "Server not configured",
        "Chargement…" => "Loading…",
        "Glisser pour déplacer · double-clic ou clic droit : alarmes et réglages" => "Drag to move · double-click or right-click: alerts and settings",
        "🔔 Alarmes" => "🔔 Alerts",
        "▭ Bandeau" => "▭ Price bar",
        "🔌 Connexion" => "🔌 Connection",
        "Connectez-vous au serveur (onglet Connexion) pour gérer vos alarmes." => "Connect to the server (Connection tab) to manage your alerts.",
        "Nouvelle alarme" => "New alert",
        "Symbole" => "Symbol",
        "Prix cible" => "Target price",
        "Note" => "Note",
        "facultatif" => "optional",
        "＋ Créer l'alarme" => "＋ Create alert",
        "Alarme créée ✔" => "Alert created ✔",
        "⚠ Prix invalide" => "⚠ Invalid price",
        "Aucune alarme pour l'instant." => "No alerts yet.",
        "▲ au-dessus de" => "▲ above",
        "▼ sous" => "▼ below",
        "Alarme supprimée" => "Alert deleted",
        "Alarme réactivée" => "Alert re-armed",
        "Supprimer" => "Delete",
        "Réactiver" => "Re-arm",
        "Afficher le bandeau de prix" => "Show the price bar",
        "Lancer NidPieBar au démarrage de Windows" => "Start NidPieBar with Windows",
        "Symboles affichés dans le bandeau" => "Symbols shown in the price bar",
        "Ils viennent de votre liste de suivi (modifiable sur le site)." => "They come from your watchlist (editable on the site).",
        "Mode : vos favoris ★ du site (automatique)" => "Mode: your ★ favorites from the site (automatic)",
        "Mode : sélection personnalisée" => "Mode: custom selection",
        "Revenir aux favoris" => "Back to favorites",
        "Remettre le bandeau en bas à droite" => "Move the bar back to the bottom right",
        "Serveur NidPie" => "NidPie server",
        "L'adresse de votre serveur sur le Zima, par exemple https://zima.tailxxxx.ts.net" => "Your server address on the Zima, for example https://zima.tailxxxx.ts.net",
        "Adresse" => "Address",
        "Code d'accès" => "Access code",
        "Identifiant" => "Username",
        "Mot de passe" => "Password",
        "ou code d'accès" => "or access code",
        "Le code d'accès du serveur ouvre le compte du propriétaire." => "The server access code opens the owner's account.",
        "Identifiant ou mot de passe incorrect" => "Wrong username or password",
        "Trop d'essais : réessayez plus tard" => "Too many attempts: try again later",
        "Réponse inattendue du serveur" => "Unexpected server response",
        "Tester et enregistrer" => "Test and save",
        "Connexion…" => "Connecting…",
        "Connecté au serveur ✔" => "Connected to the server ✔",
        "Adresse non sécurisée : utilisez l'adresse https de NidPie (Réglages)" => "Insecure address: use NidPie's https address (Settings)",
        "Ouvrir le site" => "Open the site",
        "● Connecté" => "● Connected",
        "Ouvrir NidPie (site)" => "Open NidPie (site)",
        "Alarmes et réglages…" => "Alerts and settings…",
        "Afficher le bandeau" => "Show the price bar",
        "Lancer au démarrage" => "Start with Windows",
        "Quitter" => "Quit",
        "NidPieBar — Alarmes et réglages" => "NidPieBar · Alerts and settings",
        "ex : 105 000" => "e.g. 105000",
        "Erreur serveur {}" => "Server error {}",
        "Serveur injoignable ({})" => "Server unreachable ({})",
        other => other,
    }
    .to_string()
}

// ============================================================================ utilitaires
fn short(s: &str) -> &str {
    s.trim_start_matches("BINANCE:")
}

fn cur(c: &str) -> &str {
    match c {
        "EUR" => "€",
        "USD" => "$",
        "GBP" => "£",
        _ => "",
    }
}

fn fmt_price(p: f64) -> String {
    let dec = if p >= 10000.0 { 0 } else if p >= 1.0 { 2 } else { 5 };
    let s = format!("{p:.dec$}");
    let (int, frac) = match s.split_once('.') {
        Some((a, b)) => (a.to_string(), Some(b.to_string())),
        None => (s.clone(), None),
    };
    let digits: Vec<char> = int.chars().collect();
    let mut g = String::new();
    for (i, ch) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 && *ch != '-' {
            g.push('\u{202f}');
        }
        g.push(*ch);
    }
    match frac {
        Some(f) => format!("{g},{f}"),
        None => g,
    }
}

fn parse_price(s: &str) -> Option<f64> {
    let t: String = s.chars().filter(|c| !c.is_whitespace() && *c != '\u{202f}' && *c != '€' && *c != '$').collect();
    t.replace(',', ".").parse::<f64>().ok().filter(|p| *p > 0.0)
}

fn tray_image(change: Option<f64>) -> tray_icon::Icon {
    const N: usize = 32;
    let mut px = vec![0u8; N * N * 4];
    let (col, up) = match change {
        Some(c) if c >= 0.0 => ([34u8, 195, 142], true),
        Some(_) => ([240u8, 80, 95], false),
        None => ([139u8, 145, 161], true),
    };
    for y in 0..N {
        for x in 0..N {
            let i = (y * N + x) * 4;
            // fond arrondi
            let (dx, dy) = ((x as f32 - 15.5).abs(), (y as f32 - 15.5).abs());
            let r = 6.0;
            let inside = dx <= 15.5 - r || dy <= 15.5 - r || ((dx - (15.5 - r)).powi(2) + (dy - (15.5 - r)).powi(2)) <= r * r;
            if !inside {
                continue;
            }
            px[i..i + 4].copy_from_slice(&[20, 23, 30, 255]);
            // triangle
            let (fy, fx) = (y as f32, x as f32);
            let t = if up { (fy - 7.0) / 17.0 } else { (25.0 - fy) / 17.0 };
            if (0.0..=1.0).contains(&t) && (fx - 15.5).abs() <= t * 10.5 {
                px[i..i + 3].copy_from_slice(&col);
            }
        }
    }
    tray_icon::Icon::from_rgba(px, N as u32, N as u32).expect("icône")
}

fn open_url(url: &str) {
    // seulement une vraie adresse web, sans caractères interprétables par Windows
    if !(url.starts_with("http://") || url.starts_with("https://")) || url.chars().any(|c| c.is_whitespace() || "\"^&|<>%`".contains(c)) {
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // rundll32 ouvre le navigateur par défaut sans passer par cmd.exe (aucune interprétation de commande)
        let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).creation_flags(0x0800_0000).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(windows)]
mod autostart {
    use winreg::{RegKey, enums::*};
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    // nom actuel ; l'ancien (« VigieBar ») est repris puis effacé pour ne pas lancer deux fois l'appli
    const NAME: &str = "NidPieBar";
    const OLD: &str = "VigieBar";
    pub fn enabled() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(RUN)
            .map(|k| k.get_value::<String, _>(NAME).is_ok() || k.get_value::<String, _>(OLD).is_ok())
            .unwrap_or(false)
    }
    pub fn set(on: bool) {
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_SET_VALUE) {
            let _ = k.delete_value(OLD);
            if on {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = k.set_value(NAME, &format!("\"{}\"", exe.display()));
                }
            } else {
                let _ = k.delete_value(NAME);
            }
        }
    }
    /// au démarrage : si le lancement automatique est actif, il pointe vers ce programme-ci (utile après le renommage du fichier)
    pub fn refresh() {
        if enabled() {
            set(true);
        }
    }
}
#[cfg(not(windows))]
mod autostart {
    pub fn enabled() -> bool {
        false
    }
    pub fn set(_on: bool) {}
    pub fn refresh() {}
}

// ============================================================================ application
#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Alarms,
    Bar,
    Connection,
}

enum UiMsg {
    Menu(MenuEvent),
    Tray(TrayIconEvent),
}

struct Tray {
    icon: TrayIcon,
    open_site: MenuItem,
    open_panel: MenuItem,
    show_bar: CheckMenuItem,
    autostart: CheckMenuItem,
    quit: MenuItem,
}

struct VigieApp {
    cfg: Arc<Mutex<Config>>,
    sh: Arc<Mutex<Shared>>,
    wake: Sender<()>,
    ui_rx: Receiver<UiMsg>,
    tray: Option<Tray>,
    tray_key: String,
    tray_en: bool,
    panel_open: bool,
    tab: Tab,
    quitting: bool,
    bar_size: egui::Vec2,
    placed: bool,
    stable_frames: u32,
    last_pos_check: Instant,
    // formulaires
    f_symbol: String,
    f_price: String,
    f_note: String,
    f_url: String,
    f_code: String,
    f_user: String,
    f_pass: String,
    msg: Arc<Mutex<String>>,
}

impl VigieApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_style(&cc.egui_ctx);
        let cfg = load_config();
        let first_run = cfg.server_url.is_empty();
        // un jeton de session (64 caractères hexadécimaux) n'est pas montré comme code d'accès
        let is_token = cfg.code.len() == 64 && cfg.code.chars().all(|c| c.is_ascii_hexdigit());
        let (f_url, f_code, f_user) = (cfg.server_url.clone(), if is_token { String::new() } else { cfg.code.clone() }, cfg.user.clone());
        let cfg = Arc::new(Mutex::new(cfg));
        let sh = Arc::new(Mutex::new(Shared::default()));

        let (wake_tx, wake_rx) = mpsc::channel();
        {
            let (cfg, sh, ctx) = (cfg.clone(), sh.clone(), cc.egui_ctx.clone());
            std::thread::spawn(move || worker(cfg, sh, ctx, wake_rx));
        }

        // événements de l'icône et du menu -> réveillent l'interface même si le bandeau est masqué
        let (ui_tx, ui_rx) = mpsc::channel::<UiMsg>();
        {
            let (tx, ctx) = (Mutex::new(ui_tx.clone()), cc.egui_ctx.clone());
            MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                let _ = tx.lock().unwrap().send(UiMsg::Menu(e));
                ctx.request_repaint();
            })));
            let (tx, ctx) = (Mutex::new(ui_tx), cc.egui_ctx.clone());
            TrayIconEvent::set_event_handler(Some(move |e| {
                let _ = tx.lock().unwrap().send(UiMsg::Tray(e));
                ctx.request_repaint();
            }));
        }

        let tray = build_tray(cfg.lock().unwrap().bar_visible);
        VigieApp {
            cfg,
            sh,
            wake: wake_tx,
            ui_rx,
            tray,
            tray_key: String::new(),
            tray_en: false,
            panel_open: first_run,
            tab: if first_run { Tab::Connection } else { Tab::Alarms },
            quitting: false,
            bar_size: egui::vec2(260.0, 30.0),
            placed: false,
            stable_frames: 0,
            last_pos_check: Instant::now(),
            f_symbol: String::new(),
            f_price: String::new(),
            f_note: String::new(),
            f_url,
            f_code,
            f_user,
            f_pass: String::new(),
            msg: Arc::new(Mutex::new(String::new())),
        }
    }

    fn set_bar_visible(&mut self, ctx: &egui::Context, v: bool) {
        {
            let mut c = self.cfg.lock().unwrap();
            c.bar_visible = v;
            save_config(&c);
        }
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(v));
        if let Some(t) = &self.tray {
            t.show_bar.set_checked(v);
        }
    }

    /// Lance une requête en arrière-plan puis rafraîchit les données.
    fn background(&self, method: &'static str, path: String, body: Option<Value>, ok_msg: String) {
        let (c, wake, msg) = (self.cfg.lock().unwrap().clone(), self.wake.clone(), self.msg.clone());
        std::thread::spawn(move || {
            let r = api(&agent(), &c, method, &path, body);
            *msg.lock().unwrap() = match r {
                Ok(_) => ok_msg.to_string(),
                Err(e) => format!("⚠ {e}"),
            };
            let _ = wake.send(());
        });
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.ui_rx.try_recv() {
            match m {
                UiMsg::Tray(TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. })
                | UiMsg::Tray(TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }) => {
                    self.panel_open = true;
                }
                UiMsg::Tray(_) => {}
                UiMsg::Menu(e) => {
                    let Some(t) = &self.tray else { continue };
                    if e.id == t.open_site.id() {
                        open_url(&base(&self.cfg.lock().unwrap()));
                    } else if e.id == t.open_panel.id() {
                        self.panel_open = true;
                        self.tab = Tab::Alarms;
                    } else if e.id == t.show_bar.id() {
                        let v = t.show_bar.is_checked();
                        self.set_bar_visible(ctx, v);
                    } else if e.id == t.autostart.id() {
                        autostart::set(t.autostart.is_checked());
                    } else if e.id == t.quit.id() {
                        self.quitting = true;
                        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
                    }
                }
            }
        }
    }

    fn update_tray(&mut self) {
        let Some(t) = &self.tray else { return };
        if self.tray_en != en() {
            self.tray_en = en();
            t.open_site.set_text(tr("Ouvrir NidPie (site)"));
            t.open_panel.set_text(tr("Alarmes et réglages…"));
            t.show_bar.set_text(tr("Afficher le bandeau"));
            t.autostart.set_text(tr("Lancer au démarrage"));
            t.quit.set_text(tr("Quitter"));
        }
        let c = self.cfg.lock().unwrap().clone();
        let s = self.sh.lock().unwrap();
        let syms = bar_symbols(&c, &s);
        let mut lines: Vec<String> = syms
            .iter()
            .filter_map(|sym| {
                s.quotes.get(sym).map(|q| format!("{} {} {} ({:+.1}%)", short(sym), fmt_price(q.price), cur(&q.currency), q.change_pct))
            })
            .collect();
        if !s.status.is_empty() {
            lines.push(s.status.clone());
        }
        let active = s.alarms.iter().filter(|a| a.active).count();
        if active > 0 {
            lines.push(if en() { format!("🔔 {active} active alert(s)") } else { format!("🔔 {active} alarme(s) active(s)") });
        }
        let mut tip = if lines.is_empty() { "NidPieBar".to_string() } else { lines.join("\n") };
        tip.truncate(120);
        let change = syms.first().and_then(|s0| s.quotes.get(s0)).map(|q| q.change_pct);
        let key = format!("{tip}|{:?}", change.map(|c| c >= 0.0));
        if key != self.tray_key {
            let _ = t.icon.set_tooltip(Some(&tip));
            let _ = t.icon.set_icon(Some(tray_image(change)));
            self.tray_key = key;
        }
    }

    // ------------------------------------------------------------------ bandeau
    fn bar_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let c = self.cfg.lock().unwrap().clone();
        let (items, status) = {
            let s = self.sh.lock().unwrap();
            let syms = bar_symbols(&c, &s);
            let items: Vec<(String, Option<Quote>)> = syms.iter().map(|sy| (short(sy).to_string(), s.quotes.get(sy).cloned())).collect();
            let active = s.alarms.iter().filter(|a| a.active).count();
            (items, (s.status.clone(), active))
        };

        let frame = egui::Frame::new().fill(BG).corner_radius(7.0).inner_margin(egui::Margin::symmetric(11, 5)).stroke(egui::Stroke::new(1.0, Color32::from_rgb(40, 45, 58)));
        let inner = frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if items.is_empty() || (!status.0.is_empty() && items.iter().all(|i| i.1.is_none())) {
                    let t = if status.0.is_empty() { tr("Chargement…").to_string() } else { status.0.clone() };
                    ui.label(RichText::new(t).color(DIM).size(12.5));
                }
                for (i, (sym, q)) in items.iter().enumerate() {
                    if i > 0 {
                        ui.label(RichText::new("│").color(Color32::from_rgb(60, 66, 82)));
                    }
                    ui.label(RichText::new(sym).color(DIM).size(11.5).strong());
                    match q {
                        Some(q) => {
                            let col = if !status.0.is_empty() { DIM } else { TXT };
                            ui.label(RichText::new(format!("{} {}", fmt_price(q.price), cur(&q.currency))).color(col).size(13.5).strong());
                            let (arrow, c) = if q.change_pct >= 0.0 { ("+", UP) } else { ("", DOWN) };
                            ui.label(RichText::new(format!("{arrow}{:.1}%", q.change_pct)).color(c).size(11.5));
                        }
                        None => {
                            ui.label(RichText::new("…").color(DIM));
                        }
                    }
                }
                if status.1 > 0 {
                    ui.label(RichText::new(format!("🔔{}", status.1)).color(ACCENT).size(11.5));
                }
            });
        });

        // toute la surface du bandeau : glisser pour déplacer, double-clic / clic droit pour les réglages
        let rect = inner.response.rect;
        let resp = ui.interact(rect, egui::Id::unique("bar_drag"), egui::Sense::click_and_drag());
        if resp.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if resp.double_clicked() || resp.secondary_clicked() {
            self.panel_open = true;
        }
        resp.on_hover_text(tr("Glisser pour déplacer · double-clic ou clic droit : alarmes et réglages"));

        // ajuste la taille de la fenêtre au contenu
        let want = rect.size() + egui::vec2(2.0, 2.0);
        if (want - self.bar_size).length() > 1.0 {
            self.bar_size = want;
            self.stable_frames = 0;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(want));
            // ancré en bas à droite tant que l'utilisateur ne l'a pas déplacé
            if c.bar_pos.is_none() {
                self.placed = false;
            }
            ctx.request_repaint();
        } else {
            self.stable_frames += 1;
        }

        // première position : juste au-dessus de la barre des tâches, à droite
        if !self.placed && self.stable_frames >= 2 {
            let pos = match c.bar_pos {
                Some(p) => Some(egui::pos2(p[0], p[1])),
                None => ctx.input(|i| i.viewport().monitor_size).map(|m| egui::pos2(m.x - want.x - 14.0, m.y - want.y - 58.0)),
            };
            if let Some(p) = pos {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(p));
            }
            self.placed = true;
        }
        // mémorise la position après un déplacement
        if self.last_pos_check.elapsed() > Duration::from_secs(2) {
            self.last_pos_check = Instant::now();
            if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
                let p = [r.min.x.round(), r.min.y.round()];
                let mut cfg = self.cfg.lock().unwrap();
                let auto = ctx.input(|i| i.viewport().monitor_size).map(|m| [(m.x - self.bar_size.x - 14.0).round(), (m.y - self.bar_size.y - 58.0).round()]);
                let moved = cfg.bar_pos.is_some() || auto.map(|a| (a[0] - p[0]).abs() > 3.0 || (a[1] - p[1]).abs() > 3.0).unwrap_or(false);
                if self.placed && moved && cfg.bar_pos != Some(p) && cfg.bar_visible {
                    cfg.bar_pos = Some(p);
                    save_config(&cfg);
                }
            }
        }
    }

    // ------------------------------------------------------------------ fenêtre réglages
    fn panel_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.panel_open = false;
        }
        egui::Frame::central_panel(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Alarms, RichText::new(tr("🔔 Alarmes")).size(14.0));
                ui.selectable_value(&mut self.tab, Tab::Bar, RichText::new(tr("▭ Bandeau")).size(14.0));
                ui.selectable_value(&mut self.tab, Tab::Connection, RichText::new(tr("🔌 Connexion")).size(14.0));
            });
            ui.separator();
            let msg = self.msg.lock().unwrap().clone();
            match self.tab {
                Tab::Alarms => self.alarms_tab(ui),
                Tab::Bar => self.bar_tab(ui, &ctx),
                Tab::Connection => self.conn_tab(ui),
            }
            if !msg.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new(msg).color(if self.msg.lock().unwrap().starts_with('⚠') { DOWN } else { UP }));
            }
        });
    }

    fn alarms_tab(&mut self, ui: &mut egui::Ui) {
        let (watch, alarms, quotes) = {
            let s = self.sh.lock().unwrap();
            (s.watch.clone(), s.alarms.clone(), s.quotes.clone())
        };
        if watch.is_empty() {
            ui.label(RichText::new(tr("Connectez-vous au serveur (onglet Connexion) pour gérer vos alarmes.")).color(DIM));
            return;
        }
        if self.f_symbol.is_empty() || !watch.iter().any(|w| w.symbol == self.f_symbol) {
            self.f_symbol = watch[0].symbol.clone();
        }
        ui.label(RichText::new(tr("Nouvelle alarme")).strong());
        egui::Grid::new("new_alarm").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            ui.label(tr("Symbole"));
            let sel = watch.iter().find(|w| w.symbol == self.f_symbol).map(|w| format!("{} — {}", short(&w.symbol), w.name)).unwrap_or_default();
            egui::ComboBox::from_id_salt("sym").width(260.0).selected_text(sel).show_ui(ui, |ui| {
                for w in &watch {
                    if ui.selectable_label(w.symbol == self.f_symbol, format!("{} — {}", short(&w.symbol), w.name)).clicked() {
                        self.f_symbol = w.symbol.clone();
                        self.f_price.clear();
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Prix cible"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.f_price).desired_width(150.0).hint_text(tr("ex : 105 000")));
                if let Some(q) = quotes.get(&self.f_symbol) {
                    if ui.small_button(format!("{} {} {}", if en() { "current:" } else { "actuel :" }, fmt_price(q.price), cur(&q.currency))).clicked() {
                        self.f_price = fmt_price(q.price);
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Note"));
            ui.add(egui::TextEdit::singleline(&mut self.f_note).desired_width(260.0).hint_text(tr("facultatif")));
            ui.end_row();
        });
        if ui.button(RichText::new(tr("＋ Créer l'alarme")).strong()).clicked() {
            match parse_price(&self.f_price) {
                Some(p) => {
                    let name = watch.iter().find(|w| w.symbol == self.f_symbol).map(|w| w.name.clone()).unwrap_or_default();
                    let body = serde_json::json!({ "symbol": self.f_symbol, "name": name, "price": p, "note": self.f_note });
                    self.background("POST", "/alarms".into(), Some(body), tr("Alarme créée ✔"));
                    self.f_price.clear();
                    self.f_note.clear();
                }
                None => *self.msg.lock().unwrap() = tr("⚠ Prix invalide").into(),
            }
        }
        ui.add_space(6.0);
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if alarms.is_empty() {
                ui.label(RichText::new(tr("Aucune alarme pour l'instant.")).color(DIM));
            }
            let mut sorted = alarms.clone();
            sorted.sort_by_key(|a| (!a.active, -(a.triggered_at.unwrap_or(0))));
            for a in &sorted {
                ui.horizontal(|ui| {
                    let alpha = if a.active { 1.0 } else { 0.55 };
                    ui.label(RichText::new(short(&a.symbol)).strong().color(TXT.gamma_multiply(alpha)));
                    if a.kind == "pct" {
                        let (txt, col) = match a.direction.as_str() {
                            "up" => (format!("{} ≥ {} %", if en() { "rise" } else { "hausse" }, a.pct.unwrap_or(0.0)), UP),
                            "down" => (format!("{} ≥ {} %", if en() { "drop" } else { "baisse" }, a.pct.unwrap_or(0.0)), DOWN),
                            _ => (format!("{} ≥ ±{} %", if en() { "move" } else { "variation" }, a.pct.unwrap_or(0.0)), ACCENT),
                        };
                        ui.label(RichText::new(txt).color(col.gamma_multiply(alpha)));
                    } else {
                        let (arrow, col) = if a.direction == "above" { (tr("▲ au-dessus de"), UP) } else { (tr("▼ sous"), DOWN) };
                        ui.label(RichText::new(arrow).color(col.gamma_multiply(alpha)));
                        ui.label(RichText::new(fmt_price(a.price)).strong().color(TXT.gamma_multiply(alpha)));
                    }
                    if !a.active {
                        ui.label(RichText::new(format!("{} ({})", if en() { "triggered" } else { "déclenchée" }, fmt_price(a.triggered_price.unwrap_or(0.0)))).color(DIM).size(11.0));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕").on_hover_text(tr("Supprimer")).clicked() {
                            self.background("DELETE", format!("/alarms/{}", a.id), None, tr("Alarme supprimée"));
                        }
                        if !a.active && ui.small_button("↻").on_hover_text(tr("Réactiver")).clicked() {
                            self.background("POST", format!("/alarms/{}/reactivate", a.id), None, tr("Alarme réactivée"));
                        }
                    });
                });
                if let Some(n) = &a.note {
                    ui.label(RichText::new(format!("    📝 {n}")).color(DIM).size(11.0));
                }
                let _ = &a.name;
                ui.add_space(2.0);
            }
        });
    }

    fn bar_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let watch = self.sh.lock().unwrap().watch.clone();
        let mut c = self.cfg.lock().unwrap().clone();
        let mut visible = c.bar_visible;
        if ui.checkbox(&mut visible, tr("Afficher le bandeau de prix")).changed() {
            self.set_bar_visible(ctx, visible);
            c.bar_visible = visible;
        }
        let mut auto = autostart::enabled();
        if cfg!(windows) && ui.checkbox(&mut auto, tr("Lancer NidPieBar au démarrage de Windows")).changed() {
            autostart::set(auto);
            if let Some(t) = &self.tray {
                t.autostart.set_checked(auto);
            }
        }
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Symboles affichés dans le bandeau")).strong());
        ui.label(RichText::new(tr("Ils viennent de votre liste de suivi (modifiable sur le site).")).color(DIM).size(11.5));
        let defaults = bar_symbols(&Config::default(), &self.sh.lock().unwrap());
        ui.horizontal(|ui| {
            ui.label(RichText::new(if c.bar_symbols.is_empty() { tr("Mode : vos favoris ★ du site (automatique)") } else { tr("Mode : sélection personnalisée") }).color(ACCENT).size(11.5));
            if !c.bar_symbols.is_empty() && ui.small_button(tr("Revenir aux favoris")).clicked() {
                let mut cfg = self.cfg.lock().unwrap();
                cfg.bar_symbols.clear();
                save_config(&cfg);
                let _ = self.wake.send(());
            }
        });
        let mut chosen = if c.bar_symbols.is_empty() { defaults } else { c.bar_symbols.clone() };
        let mut changed = false;
        for w in &watch {
            let mut on = chosen.contains(&w.symbol);
            if ui.checkbox(&mut on, format!("{} — {}", short(&w.symbol), w.name)).changed() {
                changed = true;
                if on {
                    chosen.push(w.symbol.clone());
                } else {
                    chosen.retain(|s| s != &w.symbol);
                }
            }
        }
        if changed {
            // garde l'ordre de la liste de suivi
            let ordered: Vec<String> = watch.iter().map(|w| w.symbol.clone()).filter(|s| chosen.contains(s)).collect();
            let mut cfg = self.cfg.lock().unwrap();
            cfg.bar_symbols = ordered;
            save_config(&cfg);
            let _ = self.wake.send(());
        }
        ui.add_space(8.0);
        if ui.button(tr("Remettre le bandeau en bas à droite")).clicked() {
            let mut cfg = self.cfg.lock().unwrap();
            cfg.bar_pos = None;
            save_config(&cfg);
            self.placed = false;
        }
    }

    fn conn_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Serveur NidPie")).strong());
        ui.label(RichText::new(tr("L'adresse de votre serveur sur le Zima, par exemple https://zima.tailxxxx.ts.net")).color(DIM).size(11.5));
        egui::Grid::new("conn").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            ui.label(tr("Adresse"));
            ui.add(egui::TextEdit::singleline(&mut self.f_url).desired_width(300.0).hint_text("https://zima.tailxxxx.ts.net"));
            ui.end_row();
            ui.label(tr("Identifiant"));
            ui.add(egui::TextEdit::singleline(&mut self.f_user).desired_width(150.0));
            ui.end_row();
            ui.label(tr("Mot de passe"));
            ui.add(egui::TextEdit::singleline(&mut self.f_pass).desired_width(150.0).password(true));
            ui.end_row();
            ui.label(tr("ou code d'accès"));
            ui.add(egui::TextEdit::singleline(&mut self.f_code).desired_width(150.0).password(true));
            ui.end_row();
        });
        ui.label(RichText::new(tr("Le code d'accès du serveur ouvre le compte du propriétaire.")).color(DIM).size(11.5));
        ui.horizontal(|ui| {
            if ui.button(RichText::new(tr("Tester et enregistrer")).strong()).clicked() {
                let user = self.f_user.trim().to_string();
                let pass = std::mem::take(&mut self.f_pass);
                let kept = self.cfg.lock().unwrap().clone();
                // même identifiant sans nouveau mot de passe : on garde le jeton déjà obtenu
                let code = if !user.is_empty() && pass.is_empty() && self.f_code.trim().is_empty() && kept.user == user { kept.code.clone() } else { self.f_code.trim().to_string() };
                let mut test = Config { server_url: self.f_url.trim().to_string(), code, user: user.clone(), ..Default::default() };
                let (cfg, wake, msg) = (self.cfg.clone(), self.wake.clone(), self.msg.clone());
                *msg.lock().unwrap() = tr("Connexion…").into();
                std::thread::spawn(move || {
                    if !user.is_empty() && !pass.is_empty() {
                        match login(&agent(), &test, &user, &pass) {
                            Ok(t) => test.code = t,
                            Err(e) => {
                                *msg.lock().unwrap() = format!("⚠ {e}");
                                return;
                            }
                        }
                    } else if user.is_empty() {
                        test.user.clear();
                    }
                    let r = api(&agent(), &test, "GET", "/auth/check", None);
                    *msg.lock().unwrap() = match r {
                        Ok(_) => {
                            let mut c = cfg.lock().unwrap();
                            c.server_url = test.server_url.clone();
                            c.code = test.code.clone();
                            c.user = test.user.clone();
                            save_config(&c);
                            let _ = wake.send(());
                            tr("Connecté au serveur ✔").into()
                        }
                        Err(e) => format!("⚠ {e}"),
                    };
                });
            }
            let url = base(&self.cfg.lock().unwrap());
            if !url.is_empty() && ui.button(tr("Ouvrir le site")).clicked() {
                open_url(&url);
            }
        });
        let s = self.sh.lock().unwrap();
        ui.add_space(6.0);
        if s.connected {
            ui.label(RichText::new(tr("● Connecté")).color(UP));
        } else if !s.status.is_empty() {
            ui.label(RichText::new(format!("● {}", s.status)).color(DIM));
        }
    }
}

fn build_tray(bar_visible: bool) -> Option<Tray> {
    if std::env::var("VIGIEBAR_NOTRAY").is_ok() {
        return None;
    }
    let menu = Menu::new();
    let open_site = MenuItem::new(tr("Ouvrir NidPie (site)"), true, None);
    let open_panel = MenuItem::new(tr("Alarmes et réglages…"), true, None);
    let show_bar = CheckMenuItem::new(tr("Afficher le bandeau"), true, bar_visible, None);
    let autostart = CheckMenuItem::new(tr("Lancer au démarrage"), cfg!(windows), autostart::enabled(), None);
    let quit = MenuItem::new(tr("Quitter"), true, None);
    let _ = menu.append(&open_site);
    let _ = menu.append(&open_panel);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&show_bar);
    let _ = menu.append(&autostart);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit);
    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("NidPieBar")
        .with_icon(tray_image(None))
        .build()
        .ok()?;
    Some(Tray { icon, open_site, open_panel, show_bar, autostart, quit })
}

fn setup_style(ctx: &egui::Context) {
    // Police Segoe UI de Windows si disponible
    let mut fonts = egui::FontDefinitions::default();
    for path in ["C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\seguisb.ttf"] {
        if let Ok(bytes) = std::fs::read(path) {
            let name = if path.contains("seguisb") { "segoe_sb" } else { "segoe" };
            fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
            if name == "segoe" {
                fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, name.into());
            }
        }
    }
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\seguisym.ttf") {
        fonts.font_data.insert("segoe_sym".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().push("segoe_sym".into());
    }
    ctx.set_fonts(fonts);
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::from_rgb(20, 23, 30);
    v.window_fill = Color32::from_rgb(20, 23, 30);
    v.extreme_bg_color = Color32::from_rgb(14, 16, 21);
    v.selection.bg_fill = Color32::from_rgb(90, 70, 20);
    v.hyperlink_color = ACCENT;
    ctx.set_visuals(v);
}

impl eframe::App for VigieApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_events(ctx);
        self.update_tray();
        // fermer le bandeau (Alt+F4) le masque au lieu de quitter
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.set_bar_visible(ctx, false);
        }
        if self.panel_open && !self.cfg.lock().unwrap().bar_visible {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.cfg.lock().unwrap().bar_visible {
            self.bar_ui(ui);
        }
        if self.panel_open {
            let ctx = ui.ctx().clone();
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("vigie_panel"),
                ViewportBuilder::default()
                    .with_title(tr("NidPieBar — Alarmes et réglages"))
                    .with_inner_size([520.0, 560.0])
                    .with_min_inner_size([420.0, 380.0])
                    .with_icon(app_icon()),
                |ui, _class| self.panel_ui(ui),
            );
        }
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

/// Logo NidPie (pie) pour les fenêtres : image 64 × 64 en RGBA brut.
fn app_icon() -> std::sync::Arc<egui::IconData> {
    std::sync::Arc::new(egui::IconData { rgba: include_bytes!("../assets/icon64.rgba").to_vec(), width: 64, height: 64 })
}

fn main() -> eframe::Result {
    autostart::refresh();
    let cfg = load_config();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("NidPieBar")
            .with_icon(app_icon())
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_visible(cfg.bar_visible)
            .with_inner_size([260.0, 30.0]),
        ..Default::default()
    };
    eframe::run_native("VigieBar", options, Box::new(|cc| Ok(Box::new(VigieApp::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prix() {
        assert_eq!(fmt_price(98450.7), "98\u{202f}451");
        assert_eq!(fmt_price(3620.456), "3\u{202f}620,46");
        assert_eq!(parse_price("105 000"), Some(105000.0));
        assert_eq!(parse_price("3 620,50 €"), Some(3620.5));
        assert_eq!(enc("^GSPC,BINANCE:BTCEUR"), "%5EGSPC%2CBINANCE%3ABTCEUR");
    }
}
