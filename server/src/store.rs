//! Stockage persistant (fichier JSON dans le dossier de données).
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::sync::RwLock;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WatchItem {
    pub symbol: String,
    pub name: String,
    /// identifiant du groupe ("" = sans groupe)
    #[serde(default)]
    pub group: String,
    /// couleur du drapeau ("" = aucun)
    #[serde(default)]
    pub flag: String,
    #[serde(default)]
    pub fav: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Group {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Alarm {
    pub id: String,
    pub symbol: String,
    pub name: String,
    pub price: f64,
    /// "above" / "below" (prix) ou "up" / "down" / "both" (variation %)
    pub direction: String,
    /// "price" (prix cible) ou "pct" (variation sur 24 h / du jour)
    #[serde(default = "kind_price")]
    pub kind: String,
    #[serde(default)]
    pub pct: Option<f64>,
    pub active: bool,
    pub created_at: i64,
    #[serde(default)]
    pub triggered_at: Option<i64>,
    #[serde(default)]
    pub triggered_price: Option<f64>,
    #[serde(default)]
    pub note: Option<String>,
}

fn kind_price() -> String {
    "price".into()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Position {
    pub id: String,
    pub symbol: String,
    #[serde(default)]
    pub name: String,
    pub qty: f64,
    /// prix de revient unitaire (dans la devise du symbole), facultatif
    #[serde(default)]
    pub cost: Option<f64>,
    #[serde(default)]
    pub note: String,
    /// où se trouvent les fonds (Ledger, Coinbase, Trade Republic…), facultatif
    #[serde(default)]
    pub platform: String,
    /// historique des achats et ventes (DCA) ; s'il n'est pas vide, quantité et prix moyen en sont déduits
    #[serde(default)]
    pub ops: Vec<Op>,
    /// adresses publiques suivies (lecture seule) : si la liste n'est pas vide, la quantité suit leur solde
    #[serde(default)]
    pub wallets: Vec<Wallet>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wallet {
    pub id: String,
    /// "btc", "eth", "bsc", "sol", "tao", "near"
    pub chain: String,
    /// adresse publique, ou clé publique étendue (xpub/ypub/zpub) pour Bitcoin
    pub address: String,
    /// "native" ou symbole du jeton (USDC, CAKE…)
    #[serde(default = "native")]
    pub asset: String,
    /// dernier solde lu (rempli par le serveur)
    #[serde(default)]
    pub last: Option<f64>,
    #[serde(default)]
    pub checked: i64,
    #[serde(default)]
    pub error: String,
}
fn native() -> String {
    "native".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Op {
    pub id: String,
    /// AAAA-MM-JJ ; vide pour le « solde de départ » (position qui existait avant le suivi)
    #[serde(default)]
    pub date: String,
    /// "buy", "sell" ou "start"
    pub kind: String,
    pub qty: f64,
    /// prix unitaire dans la devise du symbole
    #[serde(default)]
    pub price: Option<f64>,
    #[serde(default)]
    pub fee: Option<f64>,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub note: String,
}

impl Position {
    /// Quantité et prix moyen d'achat déduits de l'historique (méthode du prix moyen pondéré :
    /// les achats et leurs frais font le prix moyen, les ventes réduisent la quantité sans le changer).
    pub fn apply_ops(&mut self) {
        if self.ops.is_empty() {
            return;
        }
        let (mut qty, mut held, mut spent, mut priced) = (0.0_f64, 0.0_f64, 0.0_f64, true);
        for o in &self.ops {
            if o.kind == "sell" {
                if held > 0.0 {
                    let part = (o.qty / held).min(1.0);
                    spent -= spent * part;
                    held -= o.qty.min(held);
                }
                qty -= o.qty;
            } else {
                qty += o.qty;
                held += o.qty;
                match o.price {
                    Some(p) => spent += p * o.qty + o.fee.unwrap_or(0.0),
                    None => priced = false,
                }
            }
        }
        self.qty = (qty.max(0.0) * 1e10).round() / 1e10;
        self.cost = if priced && held > 0.0 { Some(spent / held) } else { None };
    }
}

/// Portefeuille virtuel : argent fictif pour s'entraîner, ou idées « si j'avais acheté » (sans limite d'argent).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VirtualPf {
    pub id: String,
    pub name: String,
    /// argent fictif de départ, en euros ; None = sans limite (portefeuille d'idées)
    #[serde(default)]
    pub cash: Option<f64>,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub trades: Vec<VTrade>,
    /// adresses publiques suivies en lecture seule (portefeuille d'une autre personne)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addrs: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VTrade {
    pub id: String,
    /// AAAA-MM-JJ
    pub date: String,
    /// "buy" ou "sell"
    pub kind: String,
    pub symbol: String,
    #[serde(default)]
    pub name: String,
    pub qty: f64,
    /// prix unitaire dans la devise du symbole
    pub price: f64,
    #[serde(default)]
    pub cur: String,
    /// montant en euros au moment de l'opération (hors frais)
    #[serde(default)]
    pub eur: f64,
    /// frais en euros
    #[serde(default)]
    pub fee: f64,
    #[serde(default)]
    pub note: String,
}

impl VirtualPf {
    /// Nettoie ce qui vient du navigateur : tailles bornées, nombres valides, champs filtrés.
    pub fn sanitize(mut self) -> Option<VirtualPf> {
        let clean = |s: &str, n: usize| s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_string();
        let id_ok = |s: &str| !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !id_ok(&self.id) {
            return None;
        }
        self.name = clean(&self.name, 40);
        if self.name.is_empty() {
            self.name = "Portefeuille virtuel".into();
        }
        self.cash = self.cash.filter(|c| c.is_finite() && *c >= 0.0 && *c <= 1e12);
        self.created = self.created.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect();
        let num = |x: f64, max: f64| if x.is_finite() && x >= 0.0 && x <= max { x } else { 0.0 };
        self.trades = self
            .trades
            .into_iter()
            .filter_map(|mut t| {
                if !id_ok(&t.id) || !(t.kind == "buy" || t.kind == "sell") {
                    return None;
                }
                t.date = t.date.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect();
                t.symbol = t.symbol.chars().filter(|c| c.is_ascii_alphanumeric() || ":._-=^/".contains(*c)).take(40).collect();
                t.name = clean(&t.name, 80);
                t.cur = t.cur.chars().filter(|c| c.is_ascii_alphabetic()).take(5).collect::<String>().to_uppercase();
                t.note = clean(&t.note, 300);
                t.qty = num(t.qty, 1e15);
                t.price = num(t.price, 1e12);
                t.eur = num(t.eur, 1e13);
                t.fee = num(t.fee, 1e9);
                (!t.symbol.is_empty() && t.qty > 0.0).then_some(t)
            })
            .take(2000)
            .collect();
        // seulement des adresses reconnues par un réseau connu, sans doublon, 10 au plus
        let mut seen = std::collections::HashSet::new();
        self.addrs = self
            .addrs
            .into_iter()
            .map(|a| a.trim().to_string())
            .filter(|a| a.len() <= 120 && !crate::wallets::detect(a).is_empty() && seen.insert(a.clone()))
            .take(10)
            .collect();
        Some(self)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PlatformInfo {
    /// mémo personnel : marche à suivre, où sont les fonds, staking… (jamais de phrase de récupération)
    #[serde(default)]
    pub memo: String,
    /// rappel de vérification, en jours (0 = aucun)
    #[serde(default)]
    pub every_days: u32,
    /// date de la dernière vérification (AAAA-MM-JJ)
    #[serde(default)]
    pub last_check: String,
}

/// Valeur du portefeuille un jour donné (en euros).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Snapshot {
    pub date: String,
    pub value: f64,
    #[serde(default)]
    pub cost: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Telegram {
    /// langue des messages et des applis ("fr" ou "en")
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub chat_id: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Data {
    #[serde(default = "default_watchlist")]
    pub watchlist: Vec<WatchItem>,
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub alarms: Vec<Alarm>,
    /// Dessins par symbole (format libre géré par le site)
    #[serde(default)]
    pub drawings: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub positions: Vec<Position>,
    #[serde(default)]
    pub portfolio_history: Vec<Snapshot>,
    /// Mémo et rappel par plateforme
    #[serde(default)]
    pub platforms: HashMap<String, PlatformInfo>,
    /// Portefeuilles virtuels (argent fictif, idées)
    #[serde(default)]
    pub virtuals: Vec<VirtualPf>,
    /// Clé Taostats de l'utilisateur (pour lire les soldes TAO)
    #[serde(default)]
    pub taostats_key: String,
    /// Notes par symbole
    #[serde(default)]
    pub notes: HashMap<String, String>,
    #[serde(default)]
    pub telegram: Telegram,
    #[serde(default)]
    pub access_code: String,
    /// Incrémenté à chaque modification (permet aux clients de savoir s'il faut recharger)
    #[serde(default)]
    pub revision: u64,
}

fn default_watchlist() -> Vec<WatchItem> {
    [
        ("BINANCE:BTCEUR", "Bitcoin / Euro"),
        ("BINANCE:ETHEUR", "Ethereum / Euro"),
        ("^GSPC", "S&P 500"),
        ("NVDA", "NVIDIA"),
    ]
    .iter()
    .map(|(s, n)| WatchItem { symbol: s.to_string(), name: n.to_string(), group: String::new(), flag: String::new(), fav: s.starts_with("BINANCE:") })
    .collect()
}

impl Default for Data {
    fn default() -> Self {
        Data {
            watchlist: default_watchlist(),
            groups: vec![],
            alarms: vec![],
            drawings: HashMap::new(),
            positions: vec![],
            portfolio_history: vec![],
            platforms: HashMap::new(),
            virtuals: Vec::new(),
            taostats_key: String::new(),
            notes: HashMap::new(),
            telegram: Telegram::default(),
            access_code: String::new(),
            revision: 0,
        }
    }
}

pub struct Store {
    path: PathBuf,
    pub data: RwLock<Data>,
}

impl Store {
    pub fn open(dir: &str) -> Store {
        let _ = std::fs::create_dir_all(dir);
        Store::open_file(PathBuf::from(dir).join("vigie.json"))
    }

    pub fn open_file(path: PathBuf) -> Store {
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Data>(&s).ok())
            .unwrap_or_default();
        Store { path, data: RwLock::new(data) }
    }

    /// Copie datée des données dans backups/<compte>/AAAA-MM-JJ.json (une par jour, 30 gardées).
    pub fn backup(&self, data: &Data, dir: &std::path::Path, name: &str) {
        let _ = std::fs::create_dir_all(dir);
        let mut copy = data.clone();
        copy.access_code.clear();
        if let Ok(json) = serde_json::to_string(&copy) {
            let f = dir.join(format!("{name}.json"));
            if std::fs::write(&f, json).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600));
                }
            }
        }
        // ménage : on garde les 30 plus récentes
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
            files.sort();
            if files.len() > 30 {
                for f in &files[..files.len() - 30] {
                    let _ = std::fs::remove_file(f);
                }
            }
        }
    }

    /// Écrit le fichier de façon atomique (fichier temporaire puis renommage).
    pub fn save(&self, data: &mut Data) {
        data.revision += 1;
        if let Ok(json) = serde_json::to_string_pretty(&*data) {
            let tmp = self.path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                // le fichier contient le jeton Telegram : lisible par le seul propriétaire
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
                }
                let _ = std::fs::rename(&tmp, &self.path);
            }
        }
    }
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn new_id() -> String {
    use rand::Rng;
    format!("{:x}{:04x}", chrono::Utc::now().timestamp_millis(), rand::thread_rng().r#gen::<u16>())
}

/// Données de chaque compte, ouvertes à la demande. Le propriétaire garde l'ancien fichier vigie.json,
/// les autres comptes ont users/<identifiant interne>.json.
pub struct Spaces {
    dir: PathBuf,
    map: RwLock<HashMap<String, std::sync::Arc<Store>>>,
}

impl Spaces {
    pub fn new(dir: &str, owner: std::sync::Arc<Store>) -> Spaces {
        let _ = std::fs::create_dir_all(PathBuf::from(dir).join("users"));
        let mut m = HashMap::new();
        m.insert(crate::accounts::OWNER.to_string(), owner);
        Spaces { dir: PathBuf::from(dir), map: RwLock::new(m) }
    }

    pub async fn get(&self, user: &str) -> std::sync::Arc<Store> {
        if let Some(s) = self.map.read().await.get(user) {
            return s.clone();
        }
        let mut m = self.map.write().await;
        m.entry(user.to_string())
            .or_insert_with(|| {
                // identifiant interne : uniquement lettres et chiffres (jamais de chemin)
                let safe: String = user.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
                std::sync::Arc::new(Store::open_file(self.dir.join("users").join(format!("{safe}.json"))))
            })
            .clone()
    }

    pub fn backups_dir(&self, user: &str) -> PathBuf {
        let safe: String = user.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        self.dir.join("backups").join(safe)
    }

    /// Supprime les données d'un compte (fichier et sauvegardes).
    pub async fn remove(&self, user: &str) {
        if user == crate::accounts::OWNER {
            return;
        }
        if let Some(s) = self.map.write().await.remove(user) {
            let _ = std::fs::remove_file(&s.path);
        }
        let _ = std::fs::remove_dir_all(self.backups_dir(user));
    }
}

#[cfg(test)]
mod virtuels {
    use super::*;
    #[test]
    fn nettoyage() {
        let t = |id: &str, kind: &str, qty: f64| VTrade { id: id.into(), date: "2026-12-01<b>".into(), kind: kind.into(), symbol: "BINANCE:BTCEUR<script>".into(), qty, price: 50000.0, ..Default::default() };
        let v = VirtualPf { id: "v1".into(), name: "  ".into(), cash: Some(f64::NAN), trades: vec![t("a", "buy", 0.1), t("b", "hack", 1.0), t("c", "sell", -1.0), t("../x", "buy", 1.0)], ..Default::default() };
        let v = v.sanitize().unwrap();
        assert_eq!(v.name, "Portefeuille virtuel");
        assert_eq!(v.cash, None);
        assert_eq!(v.trades.len(), 1);
        assert_eq!(v.trades[0].symbol, "BINANCE:BTCEURscript");
        assert_eq!(v.trades[0].date, "2026-12-01");
        assert!(VirtualPf { id: "../../etc".into(), ..Default::default() }.sanitize().is_none());
        // adresses suivies : seules les adresses valides restent, sans doublon
        let w = VirtualPf {
            id: "w1".into(),
            addrs: vec![
                "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa".into(),
                " 1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa ".into(),
                "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045".into(),
                "http://127.0.0.1:8420/x".into(),
                "<script>".into(),
            ],
            ..Default::default()
        }
        .sanitize()
        .unwrap();
        assert_eq!(w.addrs.len(), 2);
    }
}
