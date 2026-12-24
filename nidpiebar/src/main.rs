//! NidPieBar — bandeau de prix + icône de la zone de notification, reliés au serveur NidPie.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod fenetre;

use eframe::egui::{self, Color32, RichText, ViewportBuilder, ViewportCommand, ViewportId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

// Palette de Goulot (thème sombre bleu nuit), pour que les deux logiciels se ressemblent.
const FOND: Color32 = Color32::from_rgb(0x10, 0x19, 0x25);
const PANNEAU: Color32 = Color32::from_rgb(0x12, 0x1C, 0x29);
const SURFACE: Color32 = Color32::from_rgb(0x18, 0x24, 0x34);
const SURFACE2: Color32 = Color32::from_rgb(0x1B, 0x28, 0x38);
const TABLEAU: Color32 = Color32::from_rgb(0x15, 0x21, 0x30);
const RAYURE: Color32 = Color32::from_rgb(0x19, 0x27, 0x3A);
const SURVOL: Color32 = Color32::from_rgb(0x26, 0x36, 0x4A);
const CHOISI: Color32 = Color32::from_rgb(0x22, 0x32, 0x4A);
const FILET: Color32 = Color32::from_rgb(0x2A, 0x39, 0x4A);
const FILET2: Color32 = Color32::from_rgb(0x2C, 0x3A, 0x4B);
const TXT: Color32 = Color32::from_rgb(0xEE, 0xF3, 0xF8);
const MOYEN: Color32 = Color32::from_rgb(0xC3, 0xCF, 0xDC);
const DIM: Color32 = Color32::from_rgb(0xA9, 0xB8, 0xC9);
const UP: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x84);
const DOWN: Color32 = Color32::from_rgb(0xFF, 0x7B, 0x86);
const BLEU: Color32 = Color32::from_rgb(0x4F, 0xC3, 0xF7);
const VIOLET: Color32 = Color32::from_rgb(0x9B, 0x7B, 0xFF);
const ACCENT: Color32 = Color32::from_rgb(0xF2, 0xA6, 0x5A);
const ROUGE_FERMER: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);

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
    /// place choisie à la souris, en pixels réels de l'écran (remplace bar_pos)
    #[serde(default)]
    bar_px: Option<[i32; 2]>,
    /// taille du bandeau : "compact" (par défaut), "normal" ou "grand"
    #[serde(default)]
    bar_size: String,
    #[serde(default = "yes")]
    bar_visible: bool,
}

fn config_path() -> std::path::PathBuf {
    // versions de test seulement : dossier de réglages à part, pour ne pas toucher aux vrais
    if cfg!(any(debug_assertions, feature = "essai")) {
        if let Some(d) = std::env::var_os("NIDPIEBAR_CONFIG_DIR") {
            let dir = std::path::PathBuf::from(d);
            let _ = std::fs::create_dir_all(&dir);
            return dir.join("config.json");
        }
    }
    let root = dirs::config_dir().unwrap_or_else(|| ".".into());
    let dir = root.join("NidPieBar");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("config.json");
    // ancien nom (« VigieBar ») : réglages repris une fois, puis l'ancien fichier est effacé
    let old = root.join("VigieBar");
    if !file.exists() && old.join("config.json").is_file() && std::fs::copy(old.join("config.json"), &file).is_ok() {
        let _ = std::fs::remove_file(old.join("config.json"));
        let _ = std::fs::remove_dir(&old); // seulement s'il est vide
    }
    file
}
fn load_config() -> Config {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Config { bar_visible: true, ..Default::default() })
}
fn save_config(c: &Config) {
    if let Ok(s) = serde_json::to_string_pretty(c) {
        // écrit à côté puis remplace : un PC éteint au mauvais moment ne laisse jamais un fichier à moitié écrit
        let (file, tmp) = (config_path(), config_path().with_extension("tmp"));
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(tmp, file);
        }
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
        // aucune redirection suivie : une adresse https ne peut jamais être détournée vers http.
        // Le schéma est choisi par secure() (https, ou http vers une IP de la maison seulement).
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
    if !b.to_ascii_lowercase().starts_with("https://") && !local_http(&b) {
        return Err(tr("Adresse non sécurisée : utilisez l'adresse https de NidPie, ou l'adresse IP du Zima à la maison (Réglages)"));
    }
    Ok(b)
}

/// Exception voulue par Cédric (22/12/2026) : http accepté seulement vers une adresse IP du réseau
/// de la maison (10.x, 172.16-31.x, 192.168.x), jamais vers un nom ni vers internet.
/// Le code circule alors en clair sur le réseau local : voir SECURITE.md.
fn local_http(b: &str) -> bool {
    let Some(rest) = b.strip_prefix("http://").or_else(|| b.strip_prefix("HTTP://")) else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once(':').map_or(host, |(h, port)| if port.chars().all(|c| c.is_ascii_digit()) { h } else { "" });
    match host.parse::<std::net::Ipv4Addr>() {
        Ok(ip) => ip.is_private(),
        Err(_) => false,
    }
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

/// Données d'exemple pour photographier l'interface pendant la fabrication.
/// N'existe que dans les versions de test (debug, ou option « essai ») : absent de NidPieBar.exe publié.
#[cfg(any(debug_assertions, feature = "essai"))]
fn demo(sh: &Arc<Mutex<Shared>>) -> bool {
    if std::env::var("NIDPIEBAR_DEMO").is_err() {
        return false;
    }
    let q = |p: f64, c: f64, cur: &str| Quote { price: p, change_pct: c, currency: cur.into() };
    let w = |s: &str, n: &str, f: bool| WatchItem { symbol: s.into(), name: n.into(), fav: f };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let al = |id: &str, s: &str, n: &str, p: f64, d: &str, act: bool| Alarm {
        id: id.into(),
        symbol: s.into(),
        name: n.into(),
        price: p,
        direction: d.into(),
        kind: "price".into(),
        pct: None,
        active: act,
        triggered_at: (!act).then_some(now - 3600),
        triggered_price: (!act).then_some(p - 6.0),
        note: None,
    };
    let mut s = sh.lock().unwrap();
    s.quotes = HashMap::from([
        ("BINANCE:BTCEUR".to_string(), q(92310.4, 1.24, "EUR")),
        ("BINANCE:ETHEUR".to_string(), q(2894.2, -2.73, "EUR")),
        ("BINANCE:TAOEUR".to_string(), q(412.6, -1.41, "EUR")),
        ("NVDA".to_string(), q(178.4, -1.58, "USD")),
        ("GC=F".to_string(), q(2652.1, 0.31, "USD")),
    ]);
    s.watch = vec![w("BINANCE:BTCEUR", "Bitcoin", true), w("BINANCE:ETHEUR", "Ethereum", true), w("BINANCE:TAOEUR", "Bittensor", true), w("NVDA", "Nvidia", true), w("GC=F", "Or", true)];
    s.alarms = vec![
        al("a1", "BINANCE:BTCEUR", "Bitcoin", 105000.0, "above", true),
        al("a2", "BINANCE:ETHEUR", "Ethereum", 2900.0, "below", false),
        al("a3", "BINANCE:TAOEUR", "Bittensor", 500.0, "above", true),
        al("a4", "NVDA", "Nvidia", 160.0, "below", true),
    ];
    s.connected = true;
    true
}
/// Version de test seulement : taille du bandeau lue dans « taille.txt » à côté des réglages,
/// pour que l'essai automatique sous Windows vérifie que la fenêtre suit.
fn essai_taille() -> Option<String> {
    if !cfg!(any(debug_assertions, feature = "essai")) || std::env::var("NIDPIEBAR_DEMO").is_err() {
        return None;
    }
    let t = std::fs::read_to_string(config_path().with_file_name("taille.txt")).ok()?;
    Some(t.trim().to_string())
}
/// Version de test seulement : écran ouvert au démarrage pour les photos (alarmes, bandeau, connexion).
fn demo_tab() -> Option<Tab> {
    if !cfg!(any(debug_assertions, feature = "essai")) {
        return None;
    }
    match std::env::var("NIDPIEBAR_DEMO_TAB").ok()?.as_str() {
        "bandeau" => Some(Tab::Bar),
        "connexion" => Some(Tab::Connection),
        _ => Some(Tab::Alarms),
    }
}
#[cfg(not(any(debug_assertions, feature = "essai")))]
fn demo(_sh: &Arc<Mutex<Shared>>) -> bool {
    false
}

fn worker(cfg: Arc<Mutex<Config>>, sh: Arc<Mutex<Shared>>, ctx: egui::Context, wake: Receiver<()>) {
    if demo(&sh) {
        ctx.request_repaint();
        return;
    }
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
        "Alarmes" => "Alerts",
        "Bandeau" => "Price bar",
        "Connexion" => "Connection",
        "Alarmes et bandeau de prix · relié à NidPie" => "Alerts and price bar · linked to NidPie",
        "Garder au premier plan" => "Keep on top",
        "Réduire" => "Minimize",
        "Agrandir ou restaurer" => "Maximize or restore",
        "Fermer (NidPieBar reste près de l'horloge)" => "Close (NidPieBar stays next to the clock)",
        "Cours vérifiés toutes les 10 secondes" => "Prices checked every 10 seconds",
        "Alarmes actives" => "Active alerts",
        "Déclenchées (24 h)" => "Triggered (24 h)",
        "aucune" => "none",
        "aujourd'hui" => "today",
        "Aujourd'hui" => "Today",
        "aucun symbole" => "no symbol",
        "Connecté" => "Connected",
        "À configurer" => "To set up",
        "Injoignable" => "Unreachable",
        "Serveur" => "Server",
        "Condition" => "Condition",
        "Au-dessus de" => "Above",
        "Sous" => "Below",
        "au-dessus de" => "above",
        "sous" => "below",
        "Note (facultatif)" => "Note (optional)",
        "Pourquoi cette alarme ?" => "Why this alert?",
        "Créer l'alarme" => "Create alert",
        "Prix invalide" => "Invalid price",
        "Alarme créée" => "Alert created",
        "Cours" => "Price",
        "Écart" => "Gap",
        "État" => "Status",
        "atteinte" => "reached",
        "Active" => "Active",
        "Déclenchée" => "Triggered",
        "Favoris" => "Favourites",
        "Favori précédent" => "Previous favourite",
        "Favori suivant" => "Next favourite",
        "Masquer le bandeau" => "Hide the price bar",
        "Taille" => "Size",
        "Compact" => "Compact",
        "Normal" => "Normal",
        "Grand" => "Large",
        "Votre liste de suivi est vide." => "Your watchlist is empty.",
        "Connecté au serveur" => "Connected to the server",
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
        "Adresse non sécurisée : utilisez l'adresse https de NidPie, ou l'adresse IP du Zima à la maison (Réglages)" => "Insecure address: use NidPie's https address, or the Zima's IP address at home (Settings)",
        "Connexion locale non chiffrée : votre code circule en clair sur le réseau de la maison." => "Unencrypted local connection: your code travels in clear text on your home network.",
        "À la maison sans Tailscale : l'adresse IP du Zima, par exemple http://192.168.50.220:8420 (non chiffré)." => "At home without Tailscale: the Zima's IP address, for example http://192.168.50.220:8420 (unencrypted).",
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

struct NidPieApp {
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
    /// images dessinées avant de montrer le bandeau (évite le rectangle blanc au lancement)
    reveal: u8,
    /// fenêtre du bandeau pour Windows, et glisser en cours
    hwnd: Option<isize>,
    dragging: bool,
    start_frames: u8,
    /// la fenêtre des réglages doit passer au premier plan (double-clic sur le bandeau, menu de l'icône)
    panel_focus: bool,
    /// favori montré dans la carte, et depuis quand
    fav_index: usize,
    fav_since: Instant,
    stable_frames: u32,
    // formulaires
    pinned: bool,
    f_above: bool,
    f_dir_set: bool,
    f_symbol: String,
    f_price: String,
    f_note: String,
    f_url: String,
    f_code: String,
    f_user: String,
    f_pass: String,
    msg: Arc<Mutex<String>>,
}

impl NidPieApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::with_ctx(&cc.egui_ctx);
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(w)) = cc.window_handle().map(|h| h.as_raw()) {
            let id = w.hwnd.get();
            fenetre::voiler(id, true);
            fenetre::fond_sombre(id);
            app.hwnd = Some(id);
        }
        app
    }

    fn with_ctx(egui_ctx: &egui::Context) -> Self {
        setup_style(egui_ctx);
        let cfg = load_config();
        let first_run = cfg.server_url.is_empty();
        // un jeton de session (64 caractères hexadécimaux) n'est pas montré comme code d'accès
        let is_token = cfg.code.len() == 64 && cfg.code.chars().all(|c| c.is_ascii_hexdigit());
        let (f_url, f_code, f_user) = (cfg.server_url.clone(), if is_token { String::new() } else { cfg.code.clone() }, cfg.user.clone());
        let cfg = Arc::new(Mutex::new(cfg));
        let sh = Arc::new(Mutex::new(Shared::default()));

        let (wake_tx, wake_rx) = mpsc::channel();
        {
            let (cfg, sh, ctx) = (cfg.clone(), sh.clone(), egui_ctx.clone());
            std::thread::spawn(move || worker(cfg, sh, ctx, wake_rx));
        }

        // événements de l'icône et du menu -> réveillent l'interface même si le bandeau est masqué
        let (ui_tx, ui_rx) = mpsc::channel::<UiMsg>();
        {
            let (tx, ctx) = (Mutex::new(ui_tx.clone()), egui_ctx.clone());
            MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                let _ = tx.lock().unwrap().send(UiMsg::Menu(e));
                ctx.request_repaint();
            })));
            let (tx, ctx) = (Mutex::new(ui_tx), egui_ctx.clone());
            TrayIconEvent::set_event_handler(Some(move |e| {
                let _ = tx.lock().unwrap().send(UiMsg::Tray(e));
                ctx.request_repaint();
            }));
        }

        let tray = build_tray(cfg.lock().unwrap().bar_visible);
        NidPieApp {
            cfg,
            sh,
            wake: wake_tx,
            ui_rx,
            tray,
            tray_key: String::new(),
            tray_en: false,
            panel_open: first_run || demo_tab().is_some(),
            tab: demo_tab().unwrap_or(if first_run { Tab::Connection } else { Tab::Alarms }),
            quitting: false,
            bar_size: egui::vec2(260.0, 30.0),
            reveal: 0,
            hwnd: None,
            dragging: false,
            start_frames: 0,
            panel_focus: false,
            fav_index: 0,
            fav_since: Instant::now(),
            stable_frames: 0,
            pinned: false,
            f_above: true,
            f_dir_set: false,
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
            self.panel_focus = true;
                }
                UiMsg::Tray(_) => {}
                UiMsg::Menu(e) => {
                    let Some(t) = &self.tray else { continue };
                    if e.id == t.open_site.id() {
                        open_url(&base(&self.cfg.lock().unwrap()));
                    } else if e.id == t.open_panel.id() {
                        self.panel_open = true;
            self.panel_focus = true;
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

        // même allure que le bandeau de Goulot ; trois tailles au choix (Réglages → Bandeau)
        let size = essai_taille().unwrap_or_else(|| c.bar_size.clone());
        let (k, gap, mx): (f32, f32, i8) = match size.as_str() {
            "grand" => (1.15, 12.0, 12),
            "normal" => (1.0, 9.0, 10),
            _ => (0.9, 6.0, 8),
        };
        let compact = k < 0.95;
        let frame = egui::Frame::new().fill(FOND).corner_radius(0.0).inner_margin(egui::Margin { left: mx, right: 2, top: 4, bottom: 4 }).stroke(egui::Stroke::new(1.0, FILET2));
        let mut hide = false;
        let inner = frame.show(ui, |ui| {
            // hauteur de ligne propre au bandeau (les 30 px de la fenêtre des réglages le rendaient trop épais)
            ui.spacing_mut().interact_size.y = (16.0 * k).round();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = if compact { 3.0 } else { 5.0 };
                if items.is_empty() || (!status.0.is_empty() && items.iter().all(|i| i.1.is_none())) {
                    let t = if status.0.is_empty() { tr("Chargement…") } else { status.0.clone() };
                    ui.label(RichText::new(t).color(DIM).size(12.0 * k));
                }
                for (i, (sym, q)) in items.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(gap);
                    }
                    ui.label(RichText::new(sym).color(Color32::from_rgb(0x9F, 0xB0, 0xC3)).size(12.0 * k));
                    match q {
                        Some(q) => {
                            let col = if !status.0.is_empty() { DIM } else { TXT };
                            ui.label(RichText::new(format!("{} {}", fmt_price(q.price), cur(&q.currency))).color(col).size(12.5 * k).family(gras()));
                            let (sign, c) = if q.change_pct >= 0.0 { ("+", Color32::from_rgb(0x5F, 0xD0, 0x8A)) } else { ("", DOWN) };
                            let pct = if compact { format!("{sign}{:.1}%", q.change_pct) } else { format!("{sign}{:.1} %", q.change_pct) };
                            ui.label(RichText::new(pct.replace('.', ",")).color(c).size(12.0 * k));
                        }
                        None => {
                            ui.label(RichText::new("…").color(DIM));
                        }
                    }
                }
                if status.1 > 0 {
                    ui.add_space(gap);
                    // nombre d'alarmes actives : une petite cloche dessinée puis le nombre
                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0 * k, 12.0 * k), egui::Sense::hover());
                    let p = ui.painter();
                    let cc = r.center();
                    p.circle_filled(cc + egui::vec2(0.0, -0.5 * k), 3.6 * k, ACCENT);
                    p.rect_filled(egui::Rect::from_center_size(cc + egui::vec2(0.0, 1.8 * k), egui::vec2(8.0 * k, 3.0 * k)), 1.0, ACCENT);
                    p.circle_filled(cc + egui::vec2(0.0, 4.3 * k), 1.1 * k, ACCENT);
                    let r = ui.label(RichText::new(status.1.to_string()).color(ACCENT).size(12.0 * k));
                    r.on_hover_text(if en() { format!("{} active alert(s)", status.1) } else { format!("{} alarme(s) active(s)", status.1) });
                }
                // croix : masque le bandeau (il revient par l'icône près de l'horloge)
                let sz = if compact { 16.0 } else { 20.0 };
                let (r, resp) = ui.allocate_exact_size(egui::vec2(sz, sz), egui::Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 3.0, SURVOL);
                }
                let c = r.center();
                let h = sz * 0.17;
                let st = egui::Stroke::new(1.2, if resp.hovered() { TXT } else { Color32::from_rgb(0x84, 0x96, 0xAB) });
                ui.painter().line_segment([c + egui::vec2(-h, -h), c + egui::vec2(h, h)], st);
                ui.painter().line_segment([c + egui::vec2(h, -h), c + egui::vec2(-h, h)], st);
                if resp.on_hover_text(tr("Masquer le bandeau")).clicked() {
                    hide = true;
                }
            });
        });
        if hide {
            self.set_bar_visible(&ctx, false);
        }

        // toute la surface du bandeau : glisser pour déplacer, double-clic / clic droit pour les réglages
        let rect = inner.response.rect;
        let grab = egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x - 22.0, rect.max.y));
        let resp = ui.interact(grab, ui.scope_id().with("bar_drag"), egui::Sense::click_and_drag());
        if resp.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            self.dragging = true;
        }
        if resp.double_clicked() || resp.secondary_clicked() {
            self.panel_open = true;
            self.panel_focus = true;
        }
        resp.on_hover_text(tr("Glisser pour déplacer · double-clic ou clic droit : alarmes et réglages"));

        // ajuste la taille de la fenêtre au contenu
        let want = rect.size() + egui::vec2(2.0, 2.0);
        if (want - self.bar_size).length() > 1.0 {
            self.bar_size = want;
            self.stable_frames = 0;
            if cfg!(any(debug_assertions, feature = "essai")) && std::env::var("NIDPIEBAR_DEMO").is_ok() {
                // journal de l'essai automatique : taille demandée à Windows
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(config_path().with_file_name("journal.txt")) {
                    let _ = writeln!(f, "taille={size} demande={:.0}x{:.0} ppp={}", want.x, want.y, ctx.pixels_per_point());
                }
            }
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(want));
            ctx.request_repaint();
        } else {
            self.stable_frames += 1;
        }

        self.place_bar(&ctx);
    }

    /// Tient le bandeau à sa place, et ne le montre qu'une fois dessiné et placé.
    /// La place n'est enregistrée qu'après un déplacement à la souris : jamais parce que Windows,
    /// au démarrage ou au branchement d'un écran, a mis la fenêtre ailleurs.
    fn place_bar(&mut self, ctx: &egui::Context) {
        let Some(id) = self.hwnd else { return };
        let Some(r) = fenetre::cadre(id) else { return };
        if self.dragging {
            if fenetre::bouton_enfonce() {
                return;
            }
            self.dragging = false;
            let mut cfg = self.cfg.lock().unwrap();
            cfg.bar_px = Some([r.x, r.y]);
            cfg.bar_pos = None;
            save_config(&cfg);
            return;
        }
        let ppp = ctx.pixels_per_point();
        let saved = {
            let cfg = self.cfg.lock().unwrap();
            cfg.bar_px.or(cfg.bar_pos.map(|p| [(p[0] * ppp).round() as i32, (p[1] * ppp).round() as i32]))
        };
        // écran encore éteint ou débranché : coin par défaut en attendant, sans oublier la place choisie
        let want = saved
            .filter(|p| fenetre::sur_un_ecran(fenetre::Cadre { x: p[0], y: p[1], ..r }))
            .or_else(|| fenetre::zone_principale().map(|z| fenetre::coin(z, r.l, r.h)));
        let Some(want) = want else { return };
        if [r.x, r.y] != want {
            fenetre::placer(id, want);
            ctx.request_repaint();
        } else if self.reveal < 6 && self.stable_frames >= 2 {
            // quelques images dessinées à la bonne place et à la bonne taille, puis on dévoile
            self.reveal += 1;
            if self.reveal == 6 {
                fenetre::voiler(id, false);
            }
            ctx.request_repaint();
        }
    }

    // ------------------------------------------------------------------ fenêtre « Alarmes et réglages »
    // Même allure que Goulot : fenêtre sans bordure Windows, en-tête maison (titre, écrans, épingle,
    // réduire, agrandir, fermer), cartes de résumé, tableau à lignes alternées, pied de page avec la version.
    fn panel_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.panel_open = false;
        }
        if self.panel_focus {
            self.panel_focus = false;
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if !maximized {
            resize_edges(&ctx);
        }
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, PANNEAU);
        ui.painter().rect_stroke(full, 0.0, egui::Stroke::new(1.0, FILET), egui::StrokeKind::Inside);
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);

        self.panel_header(ui, &ctx, maximized);

        // pied de page d'abord (réservé en bas), puis le contenu dans l'espace restant
        let foot = egui::Rect::from_min_max(egui::pos2(full.min.x, full.max.y - 30.0), full.max);
        let msg = self.msg.lock().unwrap().clone();
        let p = ui.painter();
        p.line_segment([foot.left_top(), foot.right_top()], egui::Stroke::new(1.0, Color32::from_rgb(0x24, 0x31, 0x40)));
        let (left, lcol) = if msg.is_empty() {
            let s = self.sh.lock().unwrap();
            if s.connected && local_http(&base(&self.cfg.lock().unwrap())) {
                (tr("Connexion locale non chiffrée : votre code circule en clair sur le réseau de la maison."), ACCENT)
            } else {
                (if s.connected { tr("Cours vérifiés toutes les 10 secondes") } else { s.status.clone() }, DIM)
            }
        } else if msg.starts_with('⚠') {
            (msg.clone(), DOWN)
        } else {
            (msg.clone(), UP)
        };
        p.text(egui::pos2(foot.min.x + 20.0, foot.center().y), egui::Align2::LEFT_CENTER, left, egui::FontId::proportional(12.0), lcol);
        p.text(egui::pos2(foot.max.x - 20.0, foot.center().y), egui::Align2::RIGHT_CENTER, version_text(), egui::FontId::proportional(12.0), DIM);

        let body = egui::Rect::from_min_max(egui::pos2(full.min.x + 20.0, ui.cursor().min.y + 16.0), egui::pos2(full.max.x - 20.0, foot.min.y - 14.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 12.0);
            self.summary_cards(ui);
            match self.tab {
                Tab::Alarms => self.alarms_tab(ui),
                Tab::Bar => self.bar_tab(ui, &ctx),
                Tab::Connection => self.conn_tab(ui),
            }
        });
    }

    fn panel_header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, maximized: bool) {
        let full = ui.max_rect();
        let rect = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), 78.0));
        // le fond de l'en-tête sert à déplacer la fenêtre (double-clic : agrandir ou restaurer)
        let drag = ui.interact(rect, ui.scope_id().with("entete"), egui::Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        let p = ui.painter().clone();
        p.line_segment([rect.left_bottom(), rect.right_bottom()], egui::Stroke::new(1.0, Color32::from_rgb(0x24, 0x31, 0x40)));
        // logo : une courbe qui monte, en dégradé bleu → violet
        let o = egui::pos2(rect.min.x + 20.0, rect.center().y - 20.0);
        let pts = [(5.0, 30.0), (13.0, 20.0), (20.0, 25.0), (29.0, 12.0), (35.0, 17.0)];
        for (i, w) in pts.windows(2).enumerate() {
            let t = i as f32 / 3.0;
            p.line_segment([o + egui::vec2(w[0].0, w[0].1), o + egui::vec2(w[1].0, w[1].1)], egui::Stroke::new(2.6, mix(BLEU, VIOLET, t)));
        }
        let tip = o + egui::vec2(29.0, 12.0);
        p.line_segment([tip, tip + egui::vec2(6.0, 0.0)], egui::Stroke::new(2.4, VIOLET));
        p.line_segment([tip + egui::vec2(6.0, 0.0), tip + egui::vec2(6.0, 6.0)], egui::Stroke::new(2.4, VIOLET));
        p.text(egui::pos2(rect.min.x + 74.0, rect.center().y - 9.0), egui::Align2::LEFT_CENTER, "NidPieBar", egui::FontId::new(20.0, gras()), TXT);
        p.text(egui::pos2(rect.min.x + 74.0, rect.center().y + 13.0), egui::Align2::LEFT_CENTER, tr("Alarmes et bandeau de prix · relié à NidPie"), egui::FontId::proportional(13.0), DIM);

        // écrans
        let mut x = rect.min.x + 400.0;
        for (tab, label) in [(Tab::Alarms, tr("Alarmes")), (Tab::Bar, tr("Bandeau")), (Tab::Connection, tr("Connexion"))] {
            let w = text_width(ui, &label, 14.0) + 32.0;
            let r = egui::Rect::from_center_size(egui::pos2(x + w / 2.0, rect.center().y), egui::vec2(w, 34.0));
            let resp = ui.interact(r, ui.scope_id().with(("ecran", label.as_str())), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = self.tab == tab;
            if on {
                p.rect_filled(r, 3.0, CHOISI);
                p.line_segment([r.left_bottom() + egui::vec2(0.0, -1.0), r.right_bottom() + egui::vec2(0.0, -1.0)], egui::Stroke::new(2.0, BLEU));
            } else if resp.hovered() {
                p.rect_filled(r, 3.0, SURVOL);
            }
            p.text(r.center(), egui::Align2::CENTER_CENTER, &label, if on { egui::FontId::new(14.0, gras()) } else { egui::FontId::proportional(14.0) }, if on { Color32::WHITE } else { MOYEN });
            if resp.clicked() {
                self.tab = tab;
            }
            x += w + 2.0;
        }

        // boutons de fenêtre, en haut à droite (46 × 40 comme Windows)
        let mut bx = rect.max.x - 46.0 * 4.0;
        for (i, (kind, hint)) in [(0, tr("Garder au premier plan")), (1, tr("Réduire")), (2, tr("Agrandir ou restaurer")), (3, tr("Fermer (NidPieBar reste près de l'horloge)"))].into_iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(bx, rect.min.y), egui::vec2(46.0, 40.0));
            bx += 46.0;
            let resp = ui.interact(r, ui.scope_id().with(("fenetre", i)), egui::Sense::click()).on_hover_text(hint);
            let pinned = kind == 0 && self.pinned;
            if resp.hovered() {
                p.rect_filled(r, 0.0, if kind == 3 { ROUGE_FERMER } else { SURVOL });
            } else if pinned {
                p.rect_filled(r, 0.0, Color32::from_rgb(0x1F, 0x35, 0x50));
            }
            let c = r.center();
            let col = if pinned { BLEU } else if resp.hovered() && kind == 3 { Color32::WHITE } else { Color32::from_rgb(0xD5, 0xDE, 0xE8) };
            let st = egui::Stroke::new(1.2, col);
            match kind {
                0 => {
                    // épingle
                    p.line_segment([c + egui::vec2(-1.5, -5.5), c + egui::vec2(5.5, 1.5)], egui::Stroke::new(1.5, col));
                    p.line_segment([c + egui::vec2(-4.5, -1.0), c + egui::vec2(1.0, 4.5)], egui::Stroke::new(1.5, col));
                    p.line_segment([c + egui::vec2(-1.5, -5.5), c + egui::vec2(-4.5, -1.0)], egui::Stroke::new(1.5, col));
                    p.line_segment([c + egui::vec2(5.5, 1.5), c + egui::vec2(1.0, 4.5)], egui::Stroke::new(1.5, col));
                    p.line_segment([c + egui::vec2(-1.8, 1.8), c + egui::vec2(-6.0, 6.0)], egui::Stroke::new(1.5, col));
                    if pinned {
                        p.line_segment([r.left_bottom() + egui::vec2(0.0, -1.0), r.right_bottom() + egui::vec2(0.0, -1.0)], egui::Stroke::new(2.0, BLEU));
                    }
                }
                1 => {
                    p.line_segment([c + egui::vec2(-5.0, 0.0), c + egui::vec2(5.0, 0.0)], st);
                }
                2 => {
                    p.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(9.0, 9.0)), 1.5, st, egui::StrokeKind::Middle);
                }
                _ => {
                    p.line_segment([c + egui::vec2(-5.0, -5.0), c + egui::vec2(5.0, 5.0)], st);
                    p.line_segment([c + egui::vec2(5.0, -5.0), c + egui::vec2(-5.0, 5.0)], st);
                }
            }
            if resp.clicked() {
                match kind {
                    0 => {
                        self.pinned = !self.pinned;
                        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.pinned { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal }));
                    }
                    1 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    2 => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                    _ => self.panel_open = false,
                }
            }
        }
        ui.advance_cursor_after_rect(rect);
    }

    /// Les quatre cartes du haut, communes aux trois écrans ; la troisième fait défiler les favoris.
    fn summary_cards(&mut self, ui: &mut egui::Ui) {
        let c = self.cfg.lock().unwrap().clone();
        let (active, total, recent, last, favs, connected, status) = {
            let s = self.sh.lock().unwrap();
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
            let recent: Vec<&Alarm> = s.alarms.iter().filter(|a| a.triggered_at.is_some_and(|t| now - t < 86_400)).collect();
            let last = recent.iter().max_by_key(|a| a.triggered_at).map(|a| {
                format!("{} {} {}", short(&a.symbol), if en() { "at" } else { "à" }, fmt_price(a.triggered_price.unwrap_or(a.price)))
            });
            // tous les favoris ★ du site ; sans favori, les symboles du bandeau
            let mut syms: Vec<String> = s.watch.iter().filter(|w| w.fav).map(|w| w.symbol.clone()).collect();
            if syms.is_empty() {
                syms = bar_symbols(&c, &s);
            }
            let favs: Vec<(String, Option<Quote>)> = syms
                .iter()
                .map(|sym| {
                    let name = s.watch.iter().find(|w| &w.symbol == sym).map(|w| w.name.clone()).unwrap_or_else(|| short(sym).to_string());
                    (name, s.quotes.get(sym).cloned())
                })
                .collect();
            (s.alarms.iter().filter(|a| a.active).count(), s.alarms.len(), recent.len(), last, favs, s.connected, s.status.clone())
        };
        let host = base(&c).trim_start_matches("https://").trim_start_matches("http://").to_string();
        let w = ((ui.available_width() - 3.0 * 12.0) / 4.0).max(120.0);
        // la carte des favoris passe au suivant toutes les 5 secondes
        let n = favs.len();
        if n > 0 && self.fav_since.elapsed() >= FAV_EVERY {
            self.fav_index = (self.fav_index + 1) % n;
            self.fav_since = Instant::now();
        }
        self.fav_index = if n == 0 { 0 } else { self.fav_index % n };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let _ = card(ui, w, FILET, tr("Alarmes actives"), &active.to_string(), BLEU, &if en() { format!("of {total} saved") } else { format!("sur {total} enregistrée(s)") }, DIM);
            card(
                ui,
                w,
                if recent > 0 { Color32::from_rgb(0x6B, 0x52, 0x33) } else { FILET },
                tr("Déclenchées (24 h)"),
                &recent.to_string(),
                if recent > 0 { ACCENT } else { MOYEN },
                &last.unwrap_or_else(|| tr("aucune")),
                DIM,
            );
            let r = match favs.get(self.fav_index) {
                Some((name, Some(q))) => {
                    let col = if q.change_pct >= 0.0 { UP } else { DOWN };
                    card(ui, w, FILET, name.clone(), &format!("{} {}", fmt_price(q.price), cur(&q.currency)), col, &format!("{:+.2} % {}", q.change_pct, tr("aujourd'hui")).replace('.', ","), col)
                }
                Some((name, None)) => card(ui, w, FILET, name.clone(), "…", MOYEN, &tr("Chargement…"), DIM),
                None => card(ui, w, FILET, tr("Favoris"), "—", MOYEN, &tr("aucun symbole"), DIM),
            };
            if n > 1 {
                // souris sur la carte : le défilement attend
                if ui.rect_contains_pointer(r) {
                    self.fav_since = Instant::now();
                }
                let y = r.max.y - 18.0;
                let b = |x: f32| egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(22.0, 22.0));
                if arrow(ui, b(r.max.x - 42.0), false, tr("Favori précédent")) {
                    self.fav_index = (self.fav_index + n - 1) % n;
                }
                if arrow(ui, b(r.max.x - 18.0), true, tr("Favori suivant")) {
                    self.fav_index = (self.fav_index + 1) % n;
                }
            }
            let (txt, col) = if connected { (tr("Connecté"), UP) } else if c.server_url.is_empty() { (tr("À configurer"), ACCENT) } else { (tr("Injoignable"), DOWN) };
            let note = if host.is_empty() { status } else { host };
            card_dot(ui, w, tr("Serveur"), &txt, col, &note);
        });
    }

    fn alarms_tab(&mut self, ui: &mut egui::Ui) {
        let (watch, alarms, quotes) = {
            let s = self.sh.lock().unwrap();
            (s.watch.clone(), s.alarms.clone(), s.quotes.clone())
        };
        if watch.is_empty() {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.label(RichText::new(tr("Connectez-vous au serveur (onglet Connexion) pour gérer vos alarmes.")).color(DIM)));
            return;
        }
        if self.f_symbol.is_empty() || !watch.iter().any(|w| w.symbol == self.f_symbol) {
            self.f_symbol = watch[0].symbol.clone();
        }
        // ---- nouvelle alarme, sur une ligne
        let current = quotes.get(&self.f_symbol).map(|q| q.price);
        if !self.f_dir_set {
            // sens deviné tant que la personne ne l'a pas choisi : au-dessus si la cible dépasse le cours
            if let (Some(p), Some(q)) = (parse_price(&self.f_price), current) {
                self.f_above = p >= q;
            }
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            labelled(ui, &tr("Symbole"), |ui| {
                let sel = watch.iter().find(|w| w.symbol == self.f_symbol).map(|w| format!("{} · {}", short(&w.symbol), w.name)).unwrap_or_default();
                egui::ComboBox::from_id_salt("sym").width(190.0).height(320.0).selected_text(sel).show_ui(ui, |ui| {
                    for w in &watch {
                        if ui.selectable_label(w.symbol == self.f_symbol, format!("{} · {}", short(&w.symbol), w.name)).clicked() {
                            self.f_symbol = w.symbol.clone();
                            self.f_price.clear();
                            self.f_dir_set = false;
                        }
                    }
                });
            });
            labelled(ui, &tr("Condition"), |ui| {
                let mut above = self.f_above;
                if segmented(ui, &mut above, &tr("Au-dessus de"), &tr("Sous")) {
                    self.f_above = above;
                    self.f_dir_set = true;
                }
            });
            labelled(ui, &tr("Prix cible"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.f_price).desired_width(110.0).margin(egui::Margin::symmetric(10, 7)).hint_text(current.map(fmt_price).unwrap_or_else(|| tr("ex : 105 000"))));
            });
            let note_w = (ui.available_width() - 140.0).max(120.0);
            labelled(ui, &tr("Note (facultatif)"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.f_note).desired_width(note_w).margin(egui::Margin::symmetric(10, 7)).hint_text(tr("Pourquoi cette alarme ?")));
            });
            ui.vertical(|ui| {
                ui.add_space(19.0);
                if primary_button(ui, &tr("Créer l'alarme")).clicked() {
                    match parse_price(&self.f_price) {
                        Some(p) => {
                            let name = watch.iter().find(|w| w.symbol == self.f_symbol).map(|w| w.name.clone()).unwrap_or_default();
                            let dir = if self.f_above { "above" } else { "below" };
                            let body = serde_json::json!({ "symbol": self.f_symbol, "name": name, "price": p, "direction": dir, "note": self.f_note });
                            self.background("POST", "/alarms".into(), Some(body), tr("Alarme créée"));
                            self.f_price.clear();
                            self.f_note.clear();
                            self.f_dir_set = false;
                        }
                        None => *self.msg.lock().unwrap() = format!("⚠ {}", tr("Prix invalide")),
                    }
                }
            });
        });

        // ---- tableau des alarmes
        let mut sorted = alarms.clone();
        sorted.sort_by_key(|a| (!a.active, -(a.triggered_at.unwrap_or(0))));
        let cols = [0.22, 0.24, 0.14, 0.12, 0.12, 0.16];
        table(ui, &[tr("Symbole"), tr("Condition"), tr("Cours"), tr("Écart"), tr("État"), String::new()], &cols, sorted.len(), |ui, i, widths| {
            let a = &sorted[i];
            let q = quotes.get(&a.symbol);
            cell(ui, widths[0], |ui| {
                ui.label(RichText::new(short(&a.symbol)).family(gras()).color(TXT));
                ui.label(RichText::new(&a.name).color(DIM));
            });
            cell(ui, widths[1], |ui| {
                let txt = if a.kind == "pct" {
                    let n = a.pct.unwrap_or(0.0);
                    match (a.direction.as_str(), en()) {
                        ("up", false) => format!("hausse de {n} %"),
                        ("up", true) => format!("rise of {n} %"),
                        ("down", false) => format!("baisse de {n} %"),
                        ("down", true) => format!("drop of {n} %"),
                        (_, false) => format!("variation de ±{n} %"),
                        (_, true) => format!("move of ±{n} %"),
                    }
                } else {
                    let unit = q.map(|q| cur(&q.currency)).unwrap_or_default();
                    format!("{} {} {}", if a.direction == "above" { tr("au-dessus de") } else { tr("sous") }, fmt_price(a.price), unit)
                };
                let r = ui.label(RichText::new(txt).color(TXT));
                if let Some(n) = a.note.as_ref().filter(|n| !n.is_empty()) {
                    r.on_hover_text(n);
                }
            });
            cell(ui, widths[2], |ui| {
                ui.label(RichText::new(q.map(|q| format!("{} {}", fmt_price(q.price), cur(&q.currency))).unwrap_or_else(|| "…".into())).color(TXT));
            });
            cell(ui, widths[3], |ui| {
                if !a.active {
                    ui.label(RichText::new(tr("atteinte")).color(ACCENT));
                } else if a.kind != "pct" && q.is_some_and(|q| q.price > 0.0) {
                    let gap = (a.price / q.unwrap().price - 1.0) * 100.0;
                    ui.label(RichText::new(format!("{gap:+.1} %").replace('.', ",")).color(DIM));
                } else {
                    ui.label(RichText::new("—").color(DIM));
                }
            });
            cell(ui, widths[4], |ui| {
                if a.active {
                    pill(ui, &tr("Active"), BLEU);
                } else {
                    pill(ui, &tr("Déclenchée"), ACCENT);
                }
            });
            cell(ui, widths[5], |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if small_button(ui, &tr("Supprimer")).clicked() {
                        self.background("DELETE", format!("/alarms/{}", a.id), None, tr("Alarme supprimée"));
                    }
                    if !a.active && small_button(ui, &tr("Réactiver")).clicked() {
                        self.background("POST", format!("/alarms/{}/reactivate", a.id), None, tr("Alarme réactivée"));
                    }
                });
            });
        }, &tr("Aucune alarme pour l'instant."), None);
    }

    fn bar_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let watch = self.sh.lock().unwrap().watch.clone();
        let c = self.cfg.lock().unwrap().clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            let mut visible = c.bar_visible;
            if toggle(ui, &mut visible, &tr("Afficher le bandeau de prix")) {
                self.set_bar_visible(ctx, visible);
            }
            let mut auto = autostart::enabled();
            if cfg!(windows) && toggle(ui, &mut auto, &tr("Lancer NidPieBar au démarrage de Windows")) {
                autostart::set(auto);
                if let Some(t) = &self.tray {
                    t.autostart.set_checked(auto);
                }
            }
            ui.label(RichText::new(tr("Taille")).color(DIM));
            let cur_size = match c.bar_size.as_str() { "grand" => 2, "normal" => 1, _ => 0 };
            let mut pick = cur_size;
            segmented3(ui, &mut pick, [&tr("Compact"), &tr("Normal"), &tr("Grand")]);
            if pick != cur_size {
                let mut cfg = self.cfg.lock().unwrap();
                cfg.bar_size = ["compact", "normal", "grand"][pick].to_string();
                save_config(&cfg);
            }
            if small_button(ui, &tr("Remettre le bandeau en bas à droite")).clicked() {
                let mut cfg = self.cfg.lock().unwrap();
                cfg.bar_pos = None;
                cfg.bar_px = None;
                save_config(&cfg);
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Symboles affichés dans le bandeau")).family(gras()).color(TXT));
            ui.label(RichText::new(if c.bar_symbols.is_empty() { tr("Mode : vos favoris ★ du site (automatique)") } else { tr("Mode : sélection personnalisée") }).color(ACCENT).size(12.0));
            if !c.bar_symbols.is_empty() && small_button(ui, &tr("Revenir aux favoris")).clicked() {
                let mut cfg = self.cfg.lock().unwrap();
                cfg.bar_symbols.clear();
                save_config(&cfg);
                let _ = self.wake.send(());
            }
        });
        let defaults = bar_symbols(&Config::default(), &self.sh.lock().unwrap());
        let mut chosen = if c.bar_symbols.is_empty() { defaults } else { c.bar_symbols.clone() };
        let quotes = self.sh.lock().unwrap().quotes.clone();
        let mut changed = false;
        let cols = [0.08, 0.32, 0.30, 0.30];
        table(ui, &[String::new(), tr("Symbole"), tr("Cours"), tr("Aujourd'hui")], &cols, watch.len(), |ui, i, widths| {
            let w = &watch[i];
            let mut on = chosen.contains(&w.symbol);
            cell(ui, widths[0], |ui| {
                if ui.checkbox(&mut on, "").changed() {
                    changed = true;
                    if on {
                        chosen.push(w.symbol.clone());
                    } else {
                        chosen.retain(|s| s != &w.symbol);
                    }
                }
            });
            cell(ui, widths[1], |ui| {
                ui.label(RichText::new(short(&w.symbol)).family(gras()).color(TXT));
                ui.label(RichText::new(&w.name).color(DIM));
            });
            let q = quotes.get(&w.symbol);
            cell(ui, widths[2], |ui| {
                ui.label(RichText::new(q.map(|q| format!("{} {}", fmt_price(q.price), cur(&q.currency))).unwrap_or_else(|| "…".into())).color(TXT));
            });
            cell(ui, widths[3], |ui| {
                if let Some(q) = q {
                    ui.label(RichText::new(format!("{:+.2} %", q.change_pct).replace('.', ",")).color(if q.change_pct >= 0.0 { UP } else { DOWN }));
                }
            });
        }, &tr("Votre liste de suivi est vide."), Some(&tr("Ils viennent de votre liste de suivi (modifiable sur le site).")));
        if changed {
            // garde l'ordre de la liste de suivi
            let ordered: Vec<String> = watch.iter().map(|w| w.symbol.clone()).filter(|s| chosen.contains(s)).collect();
            let mut cfg = self.cfg.lock().unwrap();
            cfg.bar_symbols = ordered;
            save_config(&cfg);
            let _ = self.wake.send(());
        }
    }

    fn conn_tab(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new().fill(SURFACE).stroke(egui::Stroke::new(1.0, FILET)).corner_radius(4.0).inner_margin(egui::Margin::same(18)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
            ui.label(RichText::new(tr("Serveur NidPie")).family(gras()).size(16.0).color(TXT));
            ui.label(RichText::new(tr("L'adresse de votre serveur sur le Zima, par exemple https://zima.tailxxxx.ts.net")).color(DIM));
            ui.label(RichText::new(tr("À la maison sans Tailscale : l'adresse IP du Zima, par exemple http://192.168.50.220:8420 (non chiffré).")).color(DIM).size(12.0));
            labelled(ui, &tr("Adresse"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.f_url).desired_width(420.0).margin(egui::Margin::symmetric(10, 7)).hint_text("https://zima.tailxxxx.ts.net"));
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                labelled(ui, &tr("Identifiant"), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.f_user).desired_width(190.0).margin(egui::Margin::symmetric(10, 7)));
                });
                labelled(ui, &tr("Mot de passe"), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.f_pass).desired_width(190.0).margin(egui::Margin::symmetric(10, 7)).password(true));
                });
                labelled(ui, &tr("ou code d'accès"), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.f_code).desired_width(190.0).margin(egui::Margin::symmetric(10, 7)).password(true));
                });
            });
            ui.label(RichText::new(tr("Le code d'accès du serveur ouvre le compte du propriétaire.")).color(DIM).size(12.0));
            if local_http(self.f_url.trim()) {
                ui.label(RichText::new(format!("⚠ {}", tr("Connexion locale non chiffrée : votre code circule en clair sur le réseau de la maison."))).color(ACCENT).size(12.0));
            }
            ui.horizontal(|ui| {
                if primary_button(ui, &tr("Tester et enregistrer")).clicked() {
                    self.test_and_save();
                }
                let url = base(&self.cfg.lock().unwrap());
                if !url.is_empty() && small_button(ui, &tr("Ouvrir le site")).clicked() {
                    open_url(&url);
                }
            });
        });
    }

    fn test_and_save(&mut self) {
        let user = self.f_user.trim().to_string();
        let pass = std::mem::take(&mut self.f_pass);
        let kept = self.cfg.lock().unwrap().clone();
        // même identifiant sans nouveau mot de passe : on garde le jeton déjà obtenu
        let code = if !user.is_empty() && pass.is_empty() && self.f_code.trim().is_empty() && kept.user == user { kept.code.clone() } else { self.f_code.trim().to_string() };
        let mut test = Config { server_url: self.f_url.trim().to_string(), code, user: user.clone(), ..Default::default() };
        let (cfg, wake, msg) = (self.cfg.clone(), self.wake.clone(), self.msg.clone());
        *msg.lock().unwrap() = tr("Connexion…");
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
                    tr("Connecté au serveur")
                }
                Err(e) => format!("⚠ {e}"),
            };
        });
    }
}

// ============================================================================ petits éléments d'interface (allure Goulot)
fn gras() -> egui::FontFamily {
    egui::FontFamily::Name("gras".into())
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn text_width(ui: &egui::Ui, t: &str, size: f32) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(t.to_string(), egui::FontId::proportional(size), TXT).size().x)
}

/// Version et date de construction, fournies par la construction automatique (GitHub).
fn version_text() -> String {
    let v = option_env!("NIDPIEBAR_VERSION").unwrap_or("dev");
    match option_env!("NIDPIEBAR_DATE") {
        Some(d) if en() => format!("NidPieBar · version {v} · built {d}"),
        Some(d) => format!("NidPieBar · version {v} · mise à jour le {}", d.replacen(' ', " à ", 1)),
        None => format!("NidPieBar · version {v}"),
    }
}

/// Durée d'affichage d'un favori avant de passer au suivant.
const FAV_EVERY: Duration = Duration::from_secs(5);

/// Carte de résumé : titre, grande valeur, petite note.
#[allow(clippy::too_many_arguments)]
fn card(ui: &mut egui::Ui, w: f32, border: Color32, title: String, value: &str, vcol: Color32, note: &str, ncol: Color32) -> egui::Rect {
    egui::Frame::new().fill(SURFACE).stroke(egui::Stroke::new(1.0, border)).corner_radius(4.0).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.set_width(w - 34.0);
        ui.set_height(70.0);
        ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(title).color(MOYEN).size(14.0));
        ui.label(RichText::new(value).color(vcol).size(24.0).family(gras()));
        ui.add(egui::Label::new(RichText::new(note).color(ncol).size(12.0)).truncate());
        });
    }).response.rect
}

fn card_dot(ui: &mut egui::Ui, w: f32, title: String, value: &str, vcol: Color32, note: &str) {
    egui::Frame::new().fill(SURFACE).stroke(egui::Stroke::new(1.0, FILET)).corner_radius(4.0).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.set_width(w - 34.0);
        ui.set_height(70.0);
        ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(title).color(MOYEN).size(14.0));
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, vcol);
            ui.label(RichText::new(value).color(TXT).size(17.0).family(gras()));
        });
        ui.add(egui::Label::new(RichText::new(note).color(DIM).size(12.0)).truncate());
        });
    });
}

/// Petite flèche dessinée (gauche ou droite) ; renvoie vrai si on a cliqué.
fn arrow(ui: &egui::Ui, r: egui::Rect, right: bool, hint: String) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(("fleche", right)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(hint);
    if resp.hovered() {
        ui.painter().rect_filled(r, 3.0, SURVOL);
    }
    let (c, d) = (r.center(), if right { 1.0 } else { -1.0 });
    let st = egui::Stroke::new(1.6, if resp.hovered() { TXT } else { DIM });
    ui.painter().line_segment([c + egui::vec2(-2.0 * d, -4.5), c + egui::vec2(2.5 * d, 0.0)], st);
    ui.painter().line_segment([c + egui::vec2(2.5 * d, 0.0), c + egui::vec2(-2.0 * d, 4.5)], st);
    resp.clicked()
}

/// Un champ avec son libellé au-dessus.
fn labelled(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(label).color(DIM).size(12.0));
        add(ui);
    });
}

/// Deux choix côte à côte ; renvoie vrai si la personne a changé de choix.
fn segmented(ui: &mut egui::Ui, first: &mut bool, a: &str, b: &str) -> bool {
    let mut changed = false;
    egui::Frame::new().fill(SURFACE2).stroke(egui::Stroke::new(1.0, FILET2)).corner_radius(3.0).inner_margin(egui::Margin::same(3)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (val, label) in [(true, a), (false, b)] {
                let w = text_width(ui, label, 13.0) + 24.0;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), egui::Sense::click());
                let on = *first == val;
                if on {
                    ui.painter().rect_filled(r, 3.0, Color32::from_rgb(0x2D, 0x3D, 0x51));
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 3.0, SURVOL);
                }
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(13.0), if on { Color32::WHITE } else { MOYEN });
                if resp.clicked() && !on {
                    *first = val;
                    changed = true;
                }
            }
        });
    });
    changed
}

/// Trois choix côte à côte (taille du bandeau).
fn segmented3(ui: &mut egui::Ui, pick: &mut usize, labels: [&str; 3]) {
    egui::Frame::new().fill(SURFACE2).stroke(egui::Stroke::new(1.0, FILET2)).corner_radius(3.0).inner_margin(egui::Margin::same(3)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, label) in labels.iter().enumerate() {
                let w = text_width(ui, label, 13.0) + 22.0;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), egui::Sense::click());
                let on = *pick == i;
                if on {
                    ui.painter().rect_filled(r, 3.0, Color32::from_rgb(0x2D, 0x3D, 0x51));
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, 3.0, SURVOL);
                }
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *label, egui::FontId::proportional(13.0), if on { Color32::WHITE } else { MOYEN });
                if resp.clicked() {
                    *pick = i;
                }
            }
        });
    });
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label).color(Color32::from_rgb(0x0B, 0x16, 0x22)).family(gras()).size(13.0)).fill(BLEU).corner_radius(3.0).min_size(egui::vec2(0.0, 30.0)))
}

fn small_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label).color(MOYEN).size(12.0)).fill(Color32::from_rgb(0x22, 0x31, 0x44)).stroke(egui::Stroke::new(1.0, Color32::from_rgb(0x33, 0x45, 0x5A))).corner_radius(3.0).min_size(egui::vec2(0.0, 26.0)))
}

/// Interrupteur façon Goulot : allumé = bleu.
fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let (r, resp) = ui.allocate_exact_size(egui::vec2(38.0, 20.0), egui::Sense::click());
        if resp.clicked() {
            *on = !*on;
            changed = true;
        }
        let t = ui.ctx().animate_bool(resp.id, *on);
        ui.painter().rect_filled(r, 10.0, mix(Color32::from_rgb(0x3A, 0x4A, 0x5E), BLEU, t));
        ui.painter().circle_filled(egui::pos2(r.min.x + 10.0 + t * 18.0, r.center().y), 7.0, Color32::WHITE);
        let l = ui.add(egui::Label::new(RichText::new(label).color(TXT)).sense(egui::Sense::click()));
        if l.clicked() {
            *on = !*on;
            changed = true;
        }
    });
    changed
}

fn pill(ui: &mut egui::Ui, label: &str, col: Color32) {
    let w = text_width(ui, label, 12.0) + 16.0;
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 20.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 10.0, col.gamma_multiply(0.18));
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(12.0), col);
}

/// Une cellule de tableau de largeur fixe.
fn cell(ui: &mut egui::Ui, w: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(egui::vec2(w, 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(w);
        ui.spacing_mut().item_spacing.x = 5.0;
        add(ui);
    });
}

/// Tableau à lignes alternées dans un cadre arrondi, avec défilement.
fn table(ui: &mut egui::Ui, heads: &[String], cols: &[f32], rows: usize, mut row: impl FnMut(&mut egui::Ui, usize, &[f32]), empty: &str, foot: Option<&str>) {
    egui::Frame::new().fill(TABLEAU).stroke(egui::Stroke::new(1.0, FILET)).corner_radius(4.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(ui.available_height());
        let inner = ui.available_width() - 28.0;
        let widths: Vec<f32> = cols.iter().map(|c| c * inner).collect();
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        // en-tête
        let (hr, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::hover());
        let mut x = hr.min.x + 14.0;
        for (h, w) in heads.iter().zip(&widths) {
            ui.painter().text(egui::pos2(x, hr.center().y), egui::Align2::LEFT_CENTER, h, egui::FontId::new(13.0, gras()), TXT);
            x += w;
        }
        ui.painter().line_segment([hr.left_bottom(), hr.right_bottom()], egui::Stroke::new(1.0, FILET));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if rows == 0 {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| ui.label(RichText::new(empty).color(DIM)));
            }
            for i in 0..rows {
                let top = ui.cursor().min;
                let rr = egui::Rect::from_min_size(top, egui::vec2(ui.available_width(), 36.0));
                let hovered = ui.rect_contains_pointer(rr);
                let bg = if hovered { Color32::from_rgb(0x1F, 0x2F, 0x44) } else if i % 2 == 1 { RAYURE } else { TABLEAU };
                ui.painter().rect_filled(rr, 0.0, bg);
                ui.allocate_ui_with_layout(rr.size(), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_space(14.0);
                    row(ui, i, &widths);
                });
            }
            if let Some(f) = foot.filter(|_| rows > 0) {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.label(RichText::new(f).color(DIM).size(12.0));
                });
            }
        });
    });
}

/// Fenêtre sans bordure : les bords et les coins servent à la redimensionner.
fn resize_edges(ctx: &egui::Context) {
    use egui::ResizeDirection as D;
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let r = ctx.content_rect();
    let m = 6.0;
    let (l, rgt, t, b) = (pos.x - r.min.x < m, r.max.x - pos.x < m, pos.y - r.min.y < m, r.max.y - pos.y < m);
    let dir = match (l, rgt, t, b) {
        (true, _, true, _) => Some(D::NorthWest),
        (_, true, true, _) => Some(D::NorthEast),
        (true, _, _, true) => Some(D::SouthWest),
        (_, true, _, true) => Some(D::SouthEast),
        (true, ..) => Some(D::West),
        (_, true, ..) => Some(D::East),
        (_, _, true, _) => Some(D::North),
        (.., true) => Some(D::South),
        _ => None,
    };
    if let Some(d) = dir {
        ctx.set_cursor_icon(match d {
            D::East | D::West => egui::CursorIcon::ResizeHorizontal,
            D::North | D::South => egui::CursorIcon::ResizeVertical,
            D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
            _ => egui::CursorIcon::ResizeNeSw,
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
        }
    }
}

fn build_tray(bar_visible: bool) -> Option<Tray> {
    if std::env::var("NIDPIEBAR_NOTRAY").is_ok() || std::env::var("VIGIEBAR_NOTRAY").is_ok() {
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
    // famille « gras » : Segoe UI Semibold sous Windows, sinon la police ordinaire
    let mut gras: Vec<String> = fonts.font_data.contains_key("segoe_sb").then(|| "segoe_sb".to_string()).into_iter().collect();
    gras.extend(fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(egui::FontFamily::Name("gras".into()), gras);
    ctx.set_fonts(fonts);
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANNEAU;
    v.window_fill = SURFACE2;
    v.window_stroke = egui::Stroke::new(1.0, FILET2);
    v.extreme_bg_color = SURFACE2;
    v.faint_bg_color = RAYURE;
    v.selection.bg_fill = Color32::from_rgb(0x1F, 0x4E, 0x6E);
    v.selection.stroke = egui::Stroke::new(1.0, BLEU);
    v.hyperlink_color = BLEU;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(3);
    }
    v.widgets.inactive.weak_bg_fill = SURFACE2;
    v.widgets.inactive.bg_fill = SURFACE2;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, FILET2);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TXT);
    v.widgets.hovered.weak_bg_fill = SURVOL;
    v.widgets.hovered.bg_fill = SURVOL;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, Color32::from_rgb(0x3D, 0x50, 0x68));
    v.widgets.active.weak_bg_fill = CHOISI;
    v.widgets.open.weak_bg_fill = CHOISI;
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TXT);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, FILET);
    // même thème sombre quel que soit le thème de Windows
    ctx.all_styles_mut(|st| {
        st.visuals = v.clone();
        st.spacing.button_padding = egui::vec2(12.0, 5.0);
        st.spacing.interact_size.y = 30.0;
    });
}

impl eframe::App for NidPieApp {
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
        let visible = self.cfg.lock().unwrap().bar_visible;
        if visible {
            self.bar_ui(ui);
        } else if self.start_frames < 3 {
            // la bibliothèque montre la fenêtre d'office au lancement : on la recache si le bandeau est masqué
            self.start_frames += 1;
            ui.ctx().send_viewport_cmd(ViewportCommand::Visible(false));
            ui.ctx().request_repaint();
        }
        if self.panel_open {
            let ctx = ui.ctx().clone();
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("vigie_panel"),
                ViewportBuilder::default()
                    .with_title("NidPieBar")
                    .with_decorations(false)
                    .with_resizable(true)
                    .with_inner_size([960.0, 620.0])
                    .with_min_inner_size([820.0, 520.0])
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

/// Moteur graphique réglé pour peser le moins possible. Par défaut, la bibliothèque prépare DirectX 12,
/// Vulkan et OpenGL (donc trois pilotes de carte graphique) en mode « performances ».
/// Mesuré sous Windows : mémoire réservée 276 Mo avec les réglages par défaut, 95 Mo avec ceux-ci.
fn affichage() -> eframe::egui_wgpu::WgpuConfiguration {
    use eframe::{egui_wgpu, wgpu};
    let mut conf = egui_wgpu::WgpuConfiguration::default();
    if cfg!(windows) {
        let mut n = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
        // WGPU_BACKEND permet de choisir un autre moteur en dépannage
        n.instance_descriptor.backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::DX12);
        n.power_preference = wgpu::PowerPreference::LowPower;
        let base = n.device_descriptor.clone();
        n.device_descriptor = Arc::new(move |a| wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, ..base(a) });
        conf.wgpu_setup = egui_wgpu::WgpuSetup::CreateNew(n);
    }
    conf
}

fn main() -> eframe::Result {
    autostart::refresh();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("NidPieBar")
            .with_icon(app_icon())
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            // toujours caché au départ : la bibliothèque le montre après la première image, voilé jusqu'à ce que place_bar le dévoile
            .with_visible(false)
            .with_inner_size([260.0, 30.0]),
        wgpu_options: affichage(),
        ..Default::default()
    };
    eframe::run_native("NidPieBar", options, Box::new(|cc| Ok(Box::new(NidPieApp::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Simule un glisser sur le bandeau et vérifie que NidPieBar demande à Windows de déplacer la fenêtre,
    /// et qu'un double-clic ouvre la fenêtre des réglages et la met au premier plan.
    #[test]
    fn bandeau_se_deplace_et_double_clic() {
        let dir = std::env::temp_dir().join(format!("npb-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("NidPieBar")).unwrap();
        std::fs::write(dir.join("NidPieBar/config.json"), r#"{"server_url":"http://192.168.1.2:8420","bar_visible":true}"#).unwrap();
        // SAFETY: test seul, avant tout fil d'exécution qui lirait ces variables
        unsafe {
            std::env::set_var("XDG_CONFIG_HOME", &dir);
            std::env::set_var("APPDATA", &dir);
            std::env::set_var("NIDPIEBAR_NOTRAY", "1");
            std::env::set_var("NIDPIEBAR_DEMO", "1");
        }
        let ctx = egui::Context::default();
        let mut app = NidPieApp::with_ctx(&ctx);
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 40.0))), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| app.bar_ui(ui));
            out.textures_delta.clear();
            out.viewport_output.get(&ViewportId::ROOT).map(|v| v.commands.clone()).unwrap_or_default()
        };
        let mv = |x: f32| egui::Event::PointerMoved(egui::pos2(x, 15.0));
        let btn = |x: f32, pressed: bool| egui::Event::PointerButton { pos: egui::pos2(x, 15.0), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for _ in 0..3 {
            frame(vec![]);
        }
        frame(vec![mv(60.0)]);
        frame(vec![btn(60.0, true)]);
        let mut cmds = Vec::new();
        for x in [66.0, 75.0, 90.0, 110.0] {
            cmds.extend(frame(vec![mv(x)]));
        }
        frame(vec![btn(110.0, false)]);
        assert!(cmds.iter().any(|c| matches!(c, ViewportCommand::StartDrag)), "pas de StartDrag : {cmds:?}");
        // double-clic : la fenêtre des réglages s'ouvre
        assert!(!app.panel_open);
        let mut frame2 = |events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 40.0))), events, ..Default::default() };
            ctx.run_ui(input, |ui| app.bar_ui(ui)).textures_delta.clear();
        };
        frame2(vec![mv(60.0)]);
        frame2(vec![btn(60.0, true)]);
        frame2(vec![btn(60.0, false)]);
        frame2(vec![btn(60.0, true)]);
        frame2(vec![btn(60.0, false)]);
        frame2(vec![]);
        assert!(app.panel_open);
        // carte des favoris : les flèches passent au suivant et au précédent
        for _ in 0..100 {
            if app.sh.lock().unwrap().watch.len() > 1 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let panneau = |app: &mut NidPieApp, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 620.0))), events, ..Default::default() };
            ctx.run_ui(input, |ui| app.panel_ui(ui)).textures_delta.clear();
        };
        let clic = |app: &mut NidPieApp, x: f32| {
            let pos = egui::pos2(x, 180.0);
            let b = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            panneau(app, vec![egui::Event::PointerMoved(pos)]);
            panneau(app, vec![]);
            panneau(app, vec![b(true)]);
            panneau(app, vec![b(false)]);
            app.fav_index
        };
        let depart = clic(&mut app, 300.0);
        assert_eq!(clic(&mut app, 689.0), depart + 1, "flèche suivant");
        assert_eq!(clic(&mut app, 665.0), depart, "flèche précédent");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn coin_du_bandeau() {
        let zone = fenetre::Cadre { x: -1920, y: 40, l: 1920, h: 1000 };
        assert_eq!(fenetre::coin(zone, 600, 28), [-614, 1002]);
    }

    #[test]
    fn http_seulement_a_la_maison() {
        for ok in ["http://192.168.50.220:8420", "http://10.0.0.5", "http://172.20.1.2:8420/", "HTTP://192.168.1.1:80"] {
            assert!(local_http(ok), "{ok}");
        }
        for no in ["http://8.8.8.8", "http://zimaos.local:8420", "http://100.89.28.108:8420", "http://192.168.1.1.evil.com", "http://192.168.1.1@evil.com", "http://evil.com/192.168.1.1", "https://192.168.1.1", "ftp://192.168.1.1"] {
            assert!(!local_http(no), "{no}");
        }
    }

    #[test]
    fn prix() {
        assert_eq!(fmt_price(98450.7), "98\u{202f}451");
        assert_eq!(fmt_price(3620.456), "3\u{202f}620,46");
        assert_eq!(parse_price("105 000"), Some(105000.0));
        assert_eq!(parse_price("3 620,50 €"), Some(3620.5));
        assert_eq!(enc("^GSPC,BINANCE:BTCEUR"), "%5EGSPC%2CBINANCE%3ABTCEUR");
    }
}
