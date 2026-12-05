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
    /// "above" ou "below"
    pub direction: String,
    pub active: bool,
    pub created_at: i64,
    #[serde(default)]
    pub triggered_at: Option<i64>,
    #[serde(default)]
    pub triggered_price: Option<f64>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Telegram {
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
