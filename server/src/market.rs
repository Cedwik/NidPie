//! Données de marché : Binance (cryptos, symboles "BINANCE:XXX") et Yahoo Finance (actions, indices, ETF…).
use rand::{Rng, SeedableRng};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Serialize, Clone, Debug)]
pub struct Candle {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Candles {
    pub symbol: String,
    pub name: String,
    pub currency: String,
    pub tf: String,
    pub candles: Vec<Candle>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Quote {
    pub price: f64,
    pub change_pct: f64,
    pub currency: String,
    pub name: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct SearchItem {
    pub symbol: String,
    pub name: String,
    pub exchange: String,
    pub kind: String,
}

/// Noms courants (en français et en anglais) qu'une recherche Yahoo ne comprend pas, comme « or » ou « pétrole ».
/// (mots-clés, symbole, nom affiché, place, type)
const CURATED: &[(&[&str], &str, &str, &str, &str)] = &[
    (&["or", "gold", "xau", "xauusd", "metal jaune"], "GC=F", "Or (once, contrat à terme COMEX)", "COMEX", "matière première"),
    (&["or", "gold", "paxg", "xau"], "BINANCE:PAXGUSDT", "PAX Gold, jeton adossé à l'or (24 h/24)", "Binance", "crypto"),
    (&["argent", "silver", "xag", "xagusd"], "SI=F", "Argent (once, contrat à terme COMEX)", "COMEX", "matière première"),
    (&["platine", "platinum"], "PL=F", "Platine (contrat à terme)", "NYMEX", "matière première"),
    (&["palladium"], "PA=F", "Palladium (contrat à terme)", "NYMEX", "matière première"),
    (&["cuivre", "copper"], "HG=F", "Cuivre (contrat à terme)", "COMEX", "matière première"),
    (&["petrole", "pétrole", "oil", "wti", "brut"], "CL=F", "Pétrole brut WTI (baril)", "NYMEX", "matière première"),
    (&["petrole", "pétrole", "oil", "brent", "brut"], "BZ=F", "Pétrole Brent (baril)", "ICE", "matière première"),
    (&["gaz", "gaz naturel", "natural gas"], "NG=F", "Gaz naturel (contrat à terme)", "NYMEX", "matière première"),
    (&["ble", "blé", "wheat"], "ZW=F", "Blé (contrat à terme)", "CBOT", "matière première"),
    (&["mais", "maïs", "corn"], "ZC=F", "Maïs (contrat à terme)", "CBOT", "matière première"),
    (&["cafe", "café", "coffee"], "KC=F", "Café (contrat à terme)", "ICE", "matière première"),
    (&["cacao", "cocoa"], "CC=F", "Cacao (contrat à terme)", "ICE", "matière première"),
    (&["sucre", "sugar"], "SB=F", "Sucre (contrat à terme)", "ICE", "matière première"),
    (&["cac", "cac 40", "cac40", "bourse de paris"], "^FCHI", "CAC 40", "Euronext Paris", "indice"),
    (&["bel 20", "bel20", "bourse de bruxelles"], "^BFX", "BEL 20", "Euronext Bruxelles", "indice"),
    (&["dax", "allemagne"], "^GDAXI", "DAX", "Francfort", "indice"),
    (&["euro stoxx", "stoxx", "eurostoxx"], "^STOXX50E", "Euro Stoxx 50", "Europe", "indice"),
    (&["s&p", "sp500", "s&p 500", "sp 500"], "^GSPC", "S&P 500", "États-Unis", "indice"),
    (&["nasdaq"], "^IXIC", "Nasdaq Composite", "États-Unis", "indice"),
    (&["dow", "dow jones"], "^DJI", "Dow Jones", "États-Unis", "indice"),
    (&["nikkei", "japon"], "^N225", "Nikkei 225", "Tokyo", "indice"),
    (&["euro dollar", "eurusd", "eur usd"], "EURUSD=X", "Euro / Dollar", "Devises", "devise"),
    (&["dollar", "usd eur", "usdeur"], "EUR=X", "Dollar / Euro", "Devises", "devise"),
    (&["livre", "gbp", "eurgbp"], "EURGBP=X", "Euro / Livre sterling", "Devises", "devise"),
    (&["franc suisse", "chf", "eurchf"], "EURCHF=X", "Euro / Franc suisse", "Devises", "devise"),
    (&["yen", "jpy", "eurjpy"], "EURJPY=X", "Euro / Yen", "Devises", "devise"),
];

/// Recherche dans les noms courants : mot-clé égal, ou commençant par la saisie (au moins 2 lettres).
fn curated(q: &str) -> Vec<SearchItem> {
    let q = q.trim().to_lowercase();
    if q.chars().count() < 2 {
        return vec![];
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    // d'abord les mots-clés exacts (« cac » = CAC 40), puis ceux qui commencent par la saisie (« cac » → cacao)
    for exact in [true, false] {
        for (keys, sym, name, ex, kind) in CURATED {
            let hit = keys.iter().any(|k| if exact { *k == q } else { q.chars().count() >= 3 && k.starts_with(&q) });
            if hit && seen.insert(*sym) {
                out.push(SearchItem { symbol: (*sym).into(), name: (*name).into(), exchange: (*ex).into(), kind: (*kind).into() });
            }
        }
    }
    out
}

pub const TIMEFRAMES: [&str; 11] = ["1m", "5m", "15m", "30m", "1h", "2h", "4h", "1d", "1w", "1M", "3M"];

fn tf_seconds(tf: &str) -> i64 {
    match tf {
        "1m" => 60,
        "5m" => 300,
        "15m" => 900,
        "30m" => 1800,
        "1h" => 3600,
        "2h" => 7200,
        "4h" => 14400,
        "1d" => 86400,
        "1w" => 604800,
        "1M" => 2_629_800,
        _ => 7_889_400,
    }
}

type Res<T> = Result<T, String>;

/// Agenda d'une action : résultats et dividendes.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Calendar {
    pub symbol: String,
    /// prochaine publication de résultats (timestamp)
    pub earnings: Option<i64>,
    pub earnings_estimate: Option<f64>,
    pub ex_dividend: Option<i64>,
    pub dividend_date: Option<i64>,
    /// dividende annuel et rendement (en %)
    pub dividend_rate: Option<f64>,
    pub dividend_yield: Option<f64>,
    pub currency: String,
    /// derniers dividendes versés : (date, montant)
    pub last_dividends: Vec<(i64, f64)>,
}

pub struct Market {
    yahoo: reqwest::Client,
    crumb: tokio::sync::Mutex<Option<(Instant, String)>>,
    calendar_cache: Mutex<HashMap<String, (Instant, Calendar)>>,
    http: reqwest::Client,
    mock: bool,
    candles_cache: Mutex<HashMap<String, (Instant, Arc<Candles>)>>,
    quotes_cache: Mutex<HashMap<String, (Instant, Quote)>>,
    /// symboles introuvables récemment : pas redemandés pendant 10 minutes (protège contre l'IP bannie)
    quotes_failed: Mutex<HashMap<String, Instant>>,
    /// logos : nombre de téléchargements dans la minute en cours (route sans compte, donc limitée)
    logo_budget: Mutex<(Instant, u32)>,
    /// (symbole, base, quote) des paires Binance actives
    binance_pairs: Mutex<Option<(Instant, Arc<Vec<(String, String, String)>>)>>,
}

const BINANCE_HOSTS: [&str; 2] = ["https://api.binance.com", "https://data-api.binance.vision"];
const YAHOO_HOSTS: [&str; 2] = ["https://query1.finance.yahoo.com", "https://query2.finance.yahoo.com"];

impl Market {
    pub fn new(mock: bool) -> Market {
        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36")
            .timeout(Duration::from_secs(12))
            .build()
            .expect("client http");
        let yahoo = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36")
            .cookie_store(true)
            .timeout(Duration::from_secs(12))
            .build()
            .expect("client yahoo");
        Market {
            yahoo,
            crumb: tokio::sync::Mutex::new(None),
            calendar_cache: Mutex::new(HashMap::new()),
            http,
            mock,
            candles_cache: Mutex::new(HashMap::new()),
            quotes_cache: Mutex::new(HashMap::new()),
            quotes_failed: Mutex::new(HashMap::new()),
            logo_budget: Mutex::new((Instant::now(), 0)),
            binance_pairs: Mutex::new(None),
        }
    }

    async fn get_json(&self, hosts: &[&str], path: &str) -> Res<Value> {
        let mut last = String::new();
        for h in hosts {
            match self.http.get(format!("{h}{path}")).send().await {
                Ok(r) if r.status().is_success() => {
                    return r.json::<Value>().await.map_err(|e| e.to_string());
                }
                Ok(r) => last = format!("HTTP {} sur {h}", r.status()),
                Err(e) => last = e.to_string(),
            }
        }
        Err(last)
    }

    // ------------------------------------------------------------------ bougies
    pub async fn candles(&self, symbol: &str, tf: &str, before: Option<i64>) -> Res<Arc<Candles>> {
        let tf = if TIMEFRAMES.contains(&tf) { tf } else { "1d" };
        let key = format!("{symbol}|{tf}|{}", before.unwrap_or(0));
        // l'historique ancien ne bouge plus : on le garde plus longtemps
        let ttl = if before.is_some() { 3600 } else if tf_seconds(tf) <= 900 { 8 } else { 20 };
        if let Some((t, c)) = self.candles_cache.lock().unwrap().get(&key) {
            if t.elapsed() < Duration::from_secs(ttl) {
                return Ok(c.clone());
            }
        }
        let c = if self.mock {
            mock_candles(symbol, tf, before)
        } else if let Some(pair) = symbol.strip_prefix("BINANCE:") {
            self.binance_candles(pair, tf, before).await?
        } else {
            self.yahoo_candles(symbol, tf, before).await?
        };
        let c = Arc::new(c);
        let mut cache = self.candles_cache.lock().unwrap();
        if cache.len() > 200 {
            // on oublie les entrées périmées pour ne pas grossir indéfiniment
            cache.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(3600));
            if cache.len() > 400 {
                cache.clear();
            }
        }
        cache.insert(key, (Instant::now(), c.clone()));
        Ok(c)
    }

    async fn binance_candles(&self, pair: &str, tf: &str, before: Option<i64>) -> Res<Candles> {
        let pair = sanitize(pair);
        let interval = if tf == "3M" { "1M" } else { tf };
        let end = before.map(|b| format!("&endTime={}", b * 1000 - 1)).unwrap_or_default();
        let v = self
            .get_json(&BINANCE_HOSTS, &format!("/api/v3/klines?symbol={pair}&interval={interval}&limit=1000{end}"))
            .await?;
        let rows = v.as_array().ok_or("réponse Binance inattendue")?;
        let f = |x: &Value| x.as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        let candles: Vec<Candle> = rows
            .iter()
            .filter_map(|r| {
                let r = r.as_array().filter(|r| r.len() >= 6)?;
                Some(Candle {
                    time: r.first()?.as_i64()? / 1000,
                    open: f(&r[1]),
                    high: f(&r[2]),
                    low: f(&r[3]),
                    close: f(&r[4]),
                    volume: f(&r[5]),
                })
            })
            .collect();
        let candles = if tf == "3M" { aggregate_quarters(&candles) } else { candles };
        let (base, quote) = self.split_pair(&pair).await;
        Ok(Candles {
            symbol: format!("BINANCE:{pair}"),
            name: format!("{base} / {quote}"),
            currency: currency_of_quote(&quote),
            tf: tf.into(),
            candles,
        })
    }

    async fn yahoo_candles(&self, symbol: &str, tf: &str, before: Option<i64>) -> Res<Candles> {
        let (interval, range) = match tf {
            "1m" => ("1m", "5d"),
            "5m" => ("5m", "1mo"),
            "15m" => ("15m", "1mo"),
            "30m" => ("30m", "1mo"),
            "1h" => ("60m", "1y"),
            "2h" => ("60m", "1y"),
            "4h" => ("60m", "2y"),
            "1d" => ("1d", "max"),
            "1w" => ("1wk", "max"),
            "1M" => ("1mo", "max"),
            _ => ("3mo", "max"),
        };
        // période demandée : tout l'historique disponible, ou une tranche plus ancienne
        let period = match before {
            None => format!("range={range}"),
            Some(b) => {
                // Yahoo limite l'intrajournalier : 1m ≈ 30 j, 5-30m ≈ 60 j, 60m ≈ 730 j ; le journalier est déjà complet
                let (span, limit) = match interval {
                    "1m" => (7 * 86400, 29 * 86400),
                    "5m" | "15m" | "30m" => (30 * 86400, 59 * 86400),
                    "60m" => (180 * 86400, 729 * 86400),
                    _ => (0, 0),
                };
                let oldest = chrono::Utc::now().timestamp() - limit;
                if span == 0 || b <= oldest {
                    return Ok(Candles { symbol: symbol.into(), name: symbol.into(), currency: String::new(), tf: tf.into(), candles: vec![] });
                }
                format!("period1={}&period2={}", (b - span).max(oldest), b - 1)
            }
        };
        let v = self
            .get_json(
                &YAHOO_HOSTS,
                &format!("/v8/finance/chart/{}?interval={interval}&{period}&includePrePost=false", urlenc(symbol)),
            )
            .await?;
        let res = &v["chart"]["result"][0];
        if res.is_null() {
            return Err(format!("symbole inconnu : {symbol}"));
        }
        let ts = res["timestamp"].as_array().cloned().unwrap_or_default();
        let q = &res["indicators"]["quote"][0];
        let col = |k: &str, i: usize| q[k][i].as_f64();
        let mut candles: Vec<Candle> = Vec::with_capacity(ts.len());
        for (i, t) in ts.iter().enumerate() {
            let (Some(t), Some(o), Some(h), Some(l), Some(c)) =
                (t.as_i64(), col("open", i), col("high", i), col("low", i), col("close", i))
            else {
                continue;
            };
            candles.push(Candle { time: t, open: o, high: h, low: l, close: c, volume: col("volume", i).unwrap_or(0.0) });
        }
        if tf == "4h" {
            candles = aggregate(&candles, 14400);
        } else if tf == "2h" {
            candles = aggregate(&candles, 7200);
        }
        let meta = &res["meta"];
        Ok(Candles {
            symbol: symbol.into(),
            name: yahoo_name(meta, symbol),
            currency: meta["currency"].as_str().unwrap_or("USD").to_string(),
            tf: tf.into(),
            candles,
        })
    }

    // ------------------------------------------------------------------ cotations
    pub async fn quotes(&self, symbols: &[String]) -> HashMap<String, Quote> {
        let mut out = HashMap::new();
        let mut missing: Vec<String> = vec![];
        {
            let cache = self.quotes_cache.lock().unwrap();
            for s in symbols {
                match cache.get(s) {
                    Some((t, q)) if t.elapsed() < Duration::from_secs(8) => {
                        out.insert(s.clone(), q.clone());
                    }
                    _ => missing.push(s.clone()),
                }
            }
        }
        {
            let failed = self.quotes_failed.lock().unwrap();
            missing.retain(|s| failed.get(s).is_none_or(|t| t.elapsed() >= Duration::from_secs(600)));
        }
        missing.truncate(300); // au plus 300 symboles demandés d'un coup
        if missing.is_empty() {
            return out;
        }
        let mut fresh: HashMap<String, Quote> = HashMap::new();
        if self.mock {
            for s in &missing {
                fresh.insert(s.clone(), mock_quote(s));
            }
        } else {
            let (bin, yah): (Vec<_>, Vec<_>) = missing.iter().partition(|s| s.starts_with("BINANCE:"));
            if !bin.is_empty() {
                if let Ok(q) = self.binance_quotes(&bin).await {
                    fresh.extend(q);
                }
            }
            // par paquets de 8 requêtes Yahoo en parallèle au plus
            let mut res = Vec::new();
            for chunk in yah.chunks(8) {
                res.extend(futures_util::future::join_all(chunk.iter().map(|s| async move { (s.to_string(), self.yahoo_quote(s).await) })).await);
            }
            for (s, q) in res {
                if let Ok(q) = q {
                    fresh.insert(s, q);
                }
            }
        }
        if !self.mock {
            let mut failed = self.quotes_failed.lock().unwrap();
            failed.retain(|_, t| t.elapsed() < Duration::from_secs(600));
            for s in missing.iter().filter(|s| !fresh.contains_key(*s)).take(5000) {
                failed.insert(s.clone(), Instant::now());
            }
        }
        let mut cache = self.quotes_cache.lock().unwrap();
        if cache.len() > 1000 {
            cache.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(600));
        }
        for (s, q) in fresh {
            cache.insert(s.clone(), (Instant::now(), q.clone()));
            out.insert(s, q);
        }
        out
    }

    /// Plus fortes hausses et baisses de tout le marché : cryptos (Binance, paires USDT assez échangées) et actions (Yahoo).
    pub async fn movers(&self) -> Value {
        if self.mock {
            let mk = |p: &str, list: &[(&str, &str, f64, f64)]| -> Vec<Value> {
                list.iter().map(|(s, n, px, c)| json!({ "symbol": format!("{p}{s}"), "name": n, "price": px, "change_pct": c, "currency": if p.is_empty() { "USD" } else { "USDT" } })).collect()
            };
            return json!({
                "crypto": { "up": mk("BINANCE:", &[("PEPEUSDT", "PEPE / USDT", 0.0000123, 24.6), ("SUIUSDT", "SUI / USDT", 4.12, 15.2), ("INJUSDT", "INJ / USDT", 31.4, 11.8), ("NEARUSDT", "NEAR / USDT", 2.95, 9.4)]),
                            "down": mk("BINANCE:", &[("WIFUSDT", "WIF / USDT", 1.92, -14.1), ("ARBUSDT", "ARB / USDT", 0.61, -9.3), ("OPUSDT", "OP / USDT", 1.48, -7.7), ("APTUSDT", "APT / USDT", 7.8, -6.2)]) },
                "stocks": { "up": mk("", &[("PLTR", "Palantir", 74.1, 8.9), ("AMD", "AMD", 182.2, 6.1), ("TSLA", "Tesla", 412.0, 4.4)]),
                            "down": mk("", &[("INTC", "Intel", 19.7, -7.5), ("NKE", "Nike", 71.3, -4.9), ("PFE", "Pfizer", 25.1, -3.2)]) },
            });
        }
        let crypto = async {
            let v = self.get_json(&BINANCE_HOSTS, "/api/v3/ticker/24hr?type=MINI").await.ok()?;
            const STABLE: &[&str] = &["USDC", "FDUSD", "TUSD", "USDP", "DAI", "BUSD", "EUR", "USDE", "PAXG", "XUSD", "USD1", "AEUR", "EURI", "BFUSD", "RLUSD"];
            let mut rows: Vec<(String, f64, f64)> = v
                .as_array()?
                .iter()
                .filter_map(|t| {
                    let s = t["symbol"].as_str()?;
                    let base = s.strip_suffix("USDT")?;
                    if base.is_empty() || STABLE.contains(&base) || base.ends_with("UP") || base.ends_with("DOWN") || base.ends_with("BULL") || base.ends_with("BEAR") {
                        return None;
                    }
                    let num = |k: &str| t[k].as_str().and_then(|x| x.parse::<f64>().ok());
                    let (last, open, vol) = (num("lastPrice")?, num("openPrice")?, num("quoteVolume")?);
                    if vol < 3_000_000.0 || open <= 0.0 || last <= 0.0 {
                        return None; // trop peu échangée : variations sans signification
                    }
                    Some((s.to_string(), last, (last / open - 1.0) * 100.0))
                })
                .collect();
            rows.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
            let row = |(s, p, c): &(String, f64, f64)| json!({ "symbol": format!("BINANCE:{s}"), "name": format!("{} / USDT", s.trim_end_matches("USDT")), "price": p, "change_pct": c, "currency": "USDT" });
            let up: Vec<Value> = rows.iter().filter(|r| r.2 > 0.0).take(10).map(row).collect();
            let down: Vec<Value> = rows.iter().rev().filter(|r| r.2 < 0.0).take(10).map(row).collect();
            Some(json!({ "up": up, "down": down }))
        };
        let stocks = async {
            let get = |id: &'static str| async move {
                let v = self.get_json(&YAHOO_HOSTS, &format!("/v1/finance/screener/predefined/saved?scrIds={id}&count=10&lang=en-US&region=US")).await.ok()?;
                let list = v["finance"]["result"][0]["quotes"].as_array()?.iter().filter_map(|q| {
                    Some(json!({
                        "symbol": q["symbol"].as_str()?,
                        "name": q["shortName"].as_str().or(q["longName"].as_str()).unwrap_or(""),
                        "price": q["regularMarketPrice"].as_f64().or(q["regularMarketPrice"]["raw"].as_f64())?,
                        "change_pct": q["regularMarketChangePercent"].as_f64().or(q["regularMarketChangePercent"]["raw"].as_f64())?,
                        "currency": q["currency"].as_str().unwrap_or("USD"),
                    }))
                }).collect::<Vec<Value>>();
                Some(list)
            };
            let (up, down) = tokio::join!(get("day_gainers"), get("day_losers"));
            if up.is_none() && down.is_none() { None } else { Some(json!({ "up": up.unwrap_or_default(), "down": down.unwrap_or_default() })) }
        };
        let (c, s) = tokio::join!(crypto, stocks);
        json!({ "crypto": c, "stocks": s })
    }

    async fn binance_quotes(&self, syms: &[&String]) -> Res<HashMap<String, Quote>> {
        let pairs: Vec<String> = syms.iter().map(|s| sanitize(s.trim_start_matches("BINANCE:"))).collect();
        let list = serde_json::to_string(&pairs).unwrap();
        let v = self.get_json(&BINANCE_HOSTS, &format!("/api/v3/ticker/24hr?symbols={}", urlenc(&list))).await?;
        let mut out = HashMap::new();
        for t in v.as_array().cloned().unwrap_or_default() {
            let pair = t["symbol"].as_str().unwrap_or_default().to_string();
            let p = t["lastPrice"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let c = t["priceChangePercent"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let (base, quote) = self.split_pair(&pair).await;
            out.insert(
                format!("BINANCE:{pair}"),
                Quote { price: p, change_pct: c, currency: currency_of_quote(&quote), name: format!("{base} / {quote}") },
            );
        }
        Ok(out)
    }

    async fn yahoo_quote(&self, symbol: &str) -> Res<Quote> {
        let v = self
            .get_json(&YAHOO_HOSTS, &format!("/v8/finance/chart/{}?interval=1d&range=5d", urlenc(symbol)))
            .await?;
        let res = &v["chart"]["result"][0];
        let meta = &res["meta"];
        let price = meta["regularMarketPrice"].as_f64().ok_or("pas de prix")?;
        // Clôture précédente : avant-dernière bougie journalière si possible
        let closes: Vec<f64> = res["indicators"]["quote"][0]["close"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
            .unwrap_or_default();
        let prev = if closes.len() >= 2 { closes[closes.len() - 2] } else { meta["chartPreviousClose"].as_f64().unwrap_or(price) };
        Ok(Quote {
            price,
            change_pct: if prev > 0.0 { (price / prev - 1.0) * 100.0 } else { 0.0 },
            currency: meta["currency"].as_str().unwrap_or("USD").to_string(),
            name: yahoo_name(meta, symbol),
        })
    }

    // ------------------------------------------------------------------ recherche
    pub async fn search(&self, q: &str) -> Vec<SearchItem> {
        let q = q.trim();
        if q.is_empty() {
            return vec![];
        }
        let mut out = curated(q);
        if self.mock {
            out.extend(mock_search(q));
            return out;
        }
        // Cryptos Binance
        let up = q.to_uppercase().replace(['/', ' ', '-'], "");
        if let Ok(pairs) = self.binance_pairs().await {
            let mut hits: Vec<&(String, String, String)> = pairs
                .iter()
                .filter(|(s, b, _)| b == &up || s.starts_with(&up))
                .collect();
            let rank = |q: &str| match q { "EUR" => 0, "USDT" => 1, "USDC" => 2, _ => 3 };
            hits.sort_by_key(|(s, b, qu)| (b != &up, s.len(), rank(qu)));
            for (s, b, qu) in hits.into_iter().take(6) {
                out.push(SearchItem {
                    symbol: format!("BINANCE:{s}"),
                    name: format!("{b} / {qu}"),
                    exchange: "Binance".into(),
                    kind: "crypto".into(),
                });
            }
        }
        // Actions / indices / ETF via Yahoo
        if let Ok(v) = self
            .get_json(&YAHOO_HOSTS, &format!("/v1/finance/search?q={}&quotesCount=12&newsCount=0&listsCount=0", urlenc(q)))
            .await
        {
            for it in v["quotes"].as_array().cloned().unwrap_or_default() {
                let Some(sym) = it["symbol"].as_str() else { continue };
                let kind = match it["quoteType"].as_str().unwrap_or("") {
                    "EQUITY" => "action",
                    "ETF" => "etf",
                    "INDEX" => "indice",
                    "CRYPTOCURRENCY" => "crypto",
                    "CURRENCY" => "devise",
                    "FUTURE" => "future",
                    "MUTUALFUND" => "fonds",
                    _ => continue,
                };
                out.push(SearchItem {
                    symbol: sym.into(),
                    name: it["longname"].as_str().or(it["shortname"].as_str()).unwrap_or(sym).into(),
                    exchange: it["exchDisp"].as_str().unwrap_or("").into(),
                    kind: kind.into(),
                });
            }
        }
        // sans doublon (Yahoo renvoie parfois aussi GC=F pour « gold »)
        let mut seen = std::collections::HashSet::new();
        out.retain(|i| seen.insert(i.symbol.clone()));
        out
    }

    async fn binance_pairs(&self) -> Res<Arc<Vec<(String, String, String)>>> {
        if let Some((t, p)) = self.binance_pairs.lock().unwrap().as_ref() {
            if t.elapsed() < Duration::from_secs(6 * 3600) {
                return Ok(p.clone());
            }
        }
        let v = self.get_json(&BINANCE_HOSTS, "/api/v3/exchangeInfo?permissions=SPOT&symbolStatus=TRADING").await?;
        let pairs: Vec<(String, String, String)> = v["symbols"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter(|s| s["status"] == "TRADING")
            .filter_map(|s| {
                let q = s["quoteAsset"].as_str()?;
                if !["USDT", "EUR", "USDC", "BTC"].contains(&q) {
                    return None;
                }
                Some((s["symbol"].as_str()?.to_string(), s["baseAsset"].as_str()?.to_string(), q.to_string()))
            })
            .collect();
        let p = Arc::new(pairs);
        *self.binance_pairs.lock().unwrap() = Some((Instant::now(), p.clone()));
        Ok(p)
    }

    // ------------------------------------------------------------------ agenda (résultats, dividendes)
    /// Jeton « crumb » de Yahoo, obligatoire pour les données détaillées (renouvelé toutes les 12 h).
    async fn yahoo_crumb(&self, refresh: bool) -> Res<String> {
        let mut c = self.crumb.lock().await;
        if let (false, Some((t, v))) = (refresh, c.as_ref()) {
            if t.elapsed() < Duration::from_secs(12 * 3600) {
                return Ok(v.clone());
            }
        }
        let _ = self.yahoo.get("https://fc.yahoo.com").send().await; // dépose le cookie de session
        let crumb = self
            .yahoo
            .get("https://query2.finance.yahoo.com/v1/test/getcrumb")
            .send()
            .await
            .map_err(|e| e.to_string())?
            .text()
            .await
            .map_err(|e| e.to_string())?;
        if crumb.is_empty() || crumb.len() > 64 || crumb.contains('<') {
            return Err("jeton Yahoo indisponible".into());
        }
        *c = Some((Instant::now(), crumb.clone()));
        Ok(crumb)
    }

    pub async fn calendar(&self, symbol: &str) -> Calendar {
        if let Some((t, c)) = self.calendar_cache.lock().unwrap().get(symbol) {
            if t.elapsed() < Duration::from_secs(6 * 3600) {
                return c.clone();
            }
        }
        let cal = if self.mock { mock_calendar(symbol) } else { self.yahoo_calendar(symbol).await };
        self.calendar_cache.lock().unwrap().insert(symbol.to_string(), (Instant::now(), cal.clone()));
        cal
    }

    async fn yahoo_calendar(&self, symbol: &str) -> Calendar {
        let mut cal = Calendar { symbol: symbol.into(), ..Default::default() };
        // 1) prochaines dates (nécessite le jeton)
        for attempt in 0..2 {
            let Ok(crumb) = self.yahoo_crumb(attempt == 1).await else { break };
            let url = format!(
                "https://query2.finance.yahoo.com/v10/finance/quoteSummary/{}?modules=calendarEvents,summaryDetail&crumb={}",
                urlenc(symbol),
                urlenc(&crumb)
            );
            let Ok(r) = self.yahoo.get(&url).send().await else { break };
            if r.status().as_u16() == 401 {
                continue; // jeton expiré : on en redemande un
            }
            let Ok(v) = r.json::<Value>().await else { break };
            let res = &v["quoteSummary"]["result"][0];
            let ce = &res["calendarEvents"];
            let now = chrono::Utc::now().timestamp();
            cal.earnings = ce["earnings"]["earningsDate"]
                .as_array()
                .and_then(|a| a.iter().filter_map(|d| d["raw"].as_i64()).filter(|t| *t >= now - 86400).min());
            cal.earnings_estimate = ce["earnings"]["earningsAverage"]["raw"].as_f64();
            cal.ex_dividend = ce["exDividendDate"]["raw"].as_i64();
            cal.dividend_date = ce["dividendDate"]["raw"].as_i64();
            let sd = &res["summaryDetail"];
            cal.dividend_rate = sd["dividendRate"]["raw"].as_f64();
            cal.dividend_yield = sd["dividendYield"]["raw"].as_f64().map(|y| y * 100.0);
            cal.currency = sd["currency"].as_str().unwrap_or("").to_string();
            break;
        }
        // 2) dividendes versés (sans jeton)
        if let Ok(v) = self
            .get_json(&YAHOO_HOSTS, &format!("/v8/finance/chart/{}?interval=1mo&range=2y&events=div", urlenc(symbol)))
            .await
        {
            let res = &v["chart"]["result"][0];
            if cal.currency.is_empty() {
                cal.currency = res["meta"]["currency"].as_str().unwrap_or("").to_string();
            }
            if let Some(divs) = res["events"]["dividends"].as_object() {
                let mut list: Vec<(i64, f64)> = divs.values().filter_map(|d| Some((d["date"].as_i64()?, d["amount"].as_f64()?))).collect();
                list.sort_by_key(|d| -d.0);
                list.truncate(8);
                cal.last_dividends = list;
            }
        }
        cal
    }

    // ------------------------------------------------------------------ logos
    /// Renvoie l'image (PNG/SVG…) du logo d'un symbole, mise en cache sur disque.
    pub async fn logo(&self, symbol: &str, cache_dir: &str) -> Option<(Vec<u8>, String)> {
        // route sans code : symbole court aux caractères attendus, et cache plafonné
        if symbol.is_empty() || symbol.len() > 24 || !symbol.chars().all(|c| c.is_ascii_alphanumeric() || ":^.=-_".contains(c)) {
            return None;
        }
        let key: String = symbol.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let dir = std::path::Path::new(cache_dir).join("logos");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join(&key);
        let miss = dir.join(format!("{key}.none"));
        if let Ok(b) = std::fs::read(&file) {
            let mime = sniff(&b);
            if mime == "image/svg+xml" {
                return None;
            }
            return Some((b, mime));
        }
        if let Ok(m) = std::fs::metadata(&miss) {
            // on réessaie une fois par semaine
            if m.modified().ok().and_then(|t| t.elapsed().ok()).map(|e| e.as_secs() < 7 * 86400).unwrap_or(true) {
                return None;
            }
        }
        if self.mock {
            return None;
        }
        // plafond sur les vrais logos seulement (les marqueurs « .none » ne bloquent pas le cache)
        let (mut logos, mut nones) = (0usize, Vec::new());
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.path().extension().is_some_and(|x| x == "none") {
                    nones.push(e.path());
                } else {
                    logos += 1;
                }
            }
        }
        if logos > 3000 {
            return None;
        }
        if nones.len() > 5000 {
            for p in nones {
                let _ = std::fs::remove_file(p);
            }
        }
        {
            // au plus 200 téléchargements de logos par minute, toutes demandes confondues
            let mut b = self.logo_budget.lock().unwrap();
            if b.0.elapsed() >= Duration::from_secs(60) {
                *b = (Instant::now(), 0);
            }
            if b.1 >= 200 {
                return None;
            }
            b.1 += 1;
        }
        let urls: Vec<String> = if let Some(pair) = symbol.strip_prefix("BINANCE:") {
            let (base, _) = self.split_pair(&sanitize(pair)).await;
            let b = base.to_lowercase();
            vec![
                format!("https://cdn.jsdelivr.net/gh/spothq/cryptocurrency-icons@master/128/color/{b}.png"),
                format!("https://assets.coincap.io/assets/icons/{b}@2x.png"),
            ]
        } else if symbol.starts_with('^') || symbol.contains('=') {
            vec![]
        } else {
            let base = symbol.split('-').next().unwrap_or(symbol);
            let mut v = vec![format!("https://financialmodelingprep.com/image-stock/{}.png", urlenc(symbol))];
            if symbol.ends_with("-USD") || symbol.ends_with("-EUR") {
                v.insert(0, format!("https://cdn.jsdelivr.net/gh/spothq/cryptocurrency-icons@master/128/color/{}.png", base.to_lowercase()));
            }
            v
        };
        for u in urls {
            if let Ok(r) = self.http.get(&u).send().await {
                if r.status().is_success() {
                    if let Ok(b) = r.bytes().await {
                        // seulement de vraies images matricielles, de taille raisonnable (jamais de SVG ni de HTML)
                        if b.len() > 100 && b.len() < 512_000 && sniff(&b) != "image/svg+xml" {
                            let _ = std::fs::write(&file, &b);
                            let mime = sniff(&b);
                            return Some((b.to_vec(), mime));
                        }
                    }
                }
            }
        }
        let _ = std::fs::write(&miss, b"");
        None
    }

    async fn split_pair(&self, pair: &str) -> (String, String) {
        if !self.mock {
            if let Ok(p) = self.binance_pairs().await {
                if let Some((_, b, q)) = p.iter().find(|(s, _, _)| s == pair) {
                    return (b.clone(), q.clone());
                }
            }
        }
        for q in ["USDT", "USDC", "FDUSD", "EUR", "BTC", "ETH"] {
            if let Some(b) = pair.strip_suffix(q) {
                if !b.is_empty() {
                    return (b.into(), q.into());
                }
            }
        }
        (pair.into(), String::new())
    }
}

// ---------------------------------------------------------------------- utilitaires
fn sniff(b: &[u8]) -> String {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png".into()
    } else if b.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg".into()
    } else if b.starts_with(b"RIFF") {
        "image/webp".into()
    } else {
        "image/svg+xml".into()
    }
}

/// Regroupe des bougies mensuelles par trimestre civil.
fn aggregate_quarters(c: &[Candle]) -> Vec<Candle> {
    use chrono::{Datelike, TimeZone};
    let mut out: Vec<Candle> = vec![];
    let mut last_key = i64::MIN;
    for k in c {
        let d = chrono::Utc.timestamp_opt(k.time, 0).single().unwrap_or_default();
        let key = d.year() as i64 * 4 + (d.month0() / 3) as i64;
        match out.last_mut() {
            Some(l) if key == last_key => {
                l.high = l.high.max(k.high);
                l.low = l.low.min(k.low);
                l.close = k.close;
                l.volume += k.volume;
            }
            _ => {
                out.push(k.clone());
                last_key = key;
            }
        }
    }
    out
}

fn sanitize(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase()
}

pub fn urlenc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn currency_of_quote(q: &str) -> String {
    match q {
        "EUR" => "EUR".into(),
        "USDT" | "USDC" | "FDUSD" | "USD" => "USD".into(),
        other => other.into(),
    }
}

fn yahoo_name(meta: &Value, symbol: &str) -> String {
    meta["longName"].as_str().or(meta["shortName"].as_str()).unwrap_or(symbol).to_string()
}

fn aggregate(c: &[Candle], step: i64) -> Vec<Candle> {
    let mut out: Vec<Candle> = vec![];
    for k in c {
        let b = k.time - k.time.rem_euclid(step);
        match out.last_mut() {
            Some(l) if l.time == b => {
                l.high = l.high.max(k.high);
                l.low = l.low.min(k.low);
                l.close = k.close;
                l.volume += k.volume;
            }
            _ => out.push(Candle { time: b, ..k.clone() }),
        }
    }
    out
}

// ---------------------------------------------------------------------- mode simulé (tests)
fn seed_of(s: &str) -> u64 {
    s.bytes().fold(1469598103934665603u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211))
}

fn mock_base(symbol: &str) -> f64 {
    if symbol.contains("BTC") {
        90000.0
    } else if symbol.contains("ETH") {
        3200.0
    } else if symbol.contains("GSPC") {
        6000.0
    } else if symbol.ends_with("=X") {
        1.08
    } else {
        50.0 + (seed_of(symbol) % 400) as f64
    }
}

fn mock_candles(symbol: &str, tf: &str, before: Option<i64>) -> Candles {
    let step = tf_seconds(tf);
    let n = 600;
    let now = before.map(|b| b - step).unwrap_or_else(|| chrono::Utc::now().timestamp());
    let last = now - now.rem_euclid(step);
    if before.is_some_and(|b| b < 1_400_000_000) {
        return Candles { symbol: symbol.into(), name: mock_name(symbol), currency: "EUR".into(), tf: tf.into(), candles: vec![] };
    }
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed_of(symbol) ^ step as u64 ^ before.unwrap_or(0) as u64);
    let vol = 0.004 * ((step as f64) / 60.0).sqrt().min(12.0);
    // on part de la fin pour que le dernier prix colle à la cotation simulée
    let mut price = mock_base(symbol);
    let mut rev: Vec<Candle> = Vec::with_capacity(n);
    for i in 0..n {
        let close = price;
        let open = close / (1.0 + rng.gen_range(-vol..vol) + 0.0002);
        let high = open.max(close) * (1.0 + rng.gen_range(0.0..vol * 0.6));
        let low = open.min(close) * (1.0 - rng.gen_range(0.0..vol * 0.6));
        rev.push(Candle { time: last - i as i64 * step, open, high, low, close, volume: rng.gen_range(10.0..1000.0) });
        price = open;
    }
    rev.reverse();
    Candles {
        symbol: symbol.into(),
        name: mock_name(symbol),
        currency: if symbol.ends_with("EUR") { "EUR".into() } else { "USD".into() },
        tf: tf.into(),
        candles: rev,
    }
}

fn mock_calendar(symbol: &str) -> Calendar {
    let now = chrono::Utc::now().timestamp();
    let h = seed_of(symbol);
    let pays = h % 3 != 0;
    Calendar {
        symbol: symbol.into(),
        earnings: Some(now + ((h % 60) as i64 + 2) * 86400),
        earnings_estimate: Some(((h % 300) as f64) / 100.0),
        ex_dividend: pays.then(|| now + ((h % 40) as i64 + 5) * 86400),
        dividend_date: pays.then(|| now + ((h % 40) as i64 + 20) * 86400),
        dividend_rate: pays.then(|| ((h % 400) as f64) / 100.0 + 0.2),
        dividend_yield: pays.then(|| ((h % 350) as f64) / 100.0 + 0.3),
        currency: "USD".into(),
        last_dividends: if pays { (1..=4).map(|i| (now - i * 91 * 86400, 0.25 + i as f64 * 0.01)).collect() } else { vec![] },
    }
}

fn mock_quote(symbol: &str) -> Quote {
    let t = chrono::Utc::now().timestamp() as f64;
    let wiggle = (t / 40.0).sin() * 0.004;
    Quote {
        price: mock_base(symbol) * (1.0 + wiggle),
        change_pct: (seed_of(symbol) % 700) as f64 / 100.0 - 3.5,
        currency: if symbol.ends_with("EUR") { "EUR".into() } else { "USD".into() },
        name: mock_name(symbol),
    }
}

fn mock_name(symbol: &str) -> String {
    match symbol {
        "BINANCE:BTCEUR" => "BTC / EUR".into(),
        "BINANCE:ETHEUR" => "ETH / EUR".into(),
        "^GSPC" => "S&P 500".into(),
        "NVDA" => "NVIDIA Corporation".into(),
        "AAPL" => "Apple Inc.".into(),
        s => s.trim_start_matches("BINANCE:").into(),
    }
}

fn mock_search(q: &str) -> Vec<SearchItem> {
    let all = [
        ("BINANCE:BTCUSDT", "BTC / USDT", "Binance", "crypto"),
        ("BINANCE:SOLEUR", "SOL / EUR", "Binance", "crypto"),
        ("AAPL", "Apple Inc.", "NASDAQ", "action"),
        ("NVDA", "NVIDIA Corporation", "NASDAQ", "action"),
        ("MSFT", "Microsoft Corporation", "NASDAQ", "action"),
        ("^GSPC", "S&P 500", "SNP", "indice"),
        ("SPY", "SPDR S&P 500 ETF", "NYSEArca", "etf"),
    ];
    let ql = q.to_lowercase();
    all.iter()
        .filter(|(s, n, _, _)| s.to_lowercase().contains(&ql) || n.to_lowercase().contains(&ql))
        .map(|(s, n, e, k)| SearchItem { symbol: s.to_string(), name: n.to_string(), exchange: e.to_string(), kind: k.to_string() })
        .collect()
}

#[cfg(test)]
mod recherche {
    use super::curated;
    #[test]
    fn noms_courants() {
        let or: Vec<String> = curated("or").into_iter().map(|i| i.symbol).collect();
        assert_eq!(or, vec!["GC=F", "BINANCE:PAXGUSDT"]);
        assert_eq!(curated("Pétrole")[0].symbol, "CL=F");
        assert_eq!(curated("gol")[0].symbol, "GC=F");
        assert!(curated("o").is_empty());
        assert_eq!(curated("cac")[0].symbol, "^FCHI");
    }
}
