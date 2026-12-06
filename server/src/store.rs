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
        let path = PathBuf::from(dir).join("vigie.json");
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Data>(&s).ok())
            .unwrap_or_default();
        Store { path, data: RwLock::new(data) }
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
