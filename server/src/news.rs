//! Actualités : flux RSS de sources fiables, archivés jour par jour,
//! regroupés par sujet et classés (un sujet repris par plusieurs sources passe devant).
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// (nom, adresse du flux, catégorie, langue)
pub const SOURCES: &[(&str, &str, &str, &str)] = &[
    ("Réserve fédérale (Fed)", "https://www.federalreserve.gov/feeds/press_all.xml", "officiel", "en"),
    ("BCE", "https://www.ecb.europa.eu/rss/press.html", "officiel", "en"),
    ("SEC", "https://www.sec.gov/news/pressreleases.rss", "officiel", "en"),
    ("MarketWatch", "https://feeds.content.dowjones.io/public/rss/mw_topstories", "presse", "en"),
    ("BBC Business", "https://feeds.bbci.co.uk/news/business/rss.xml", "presse", "en"),
    ("Le Monde Économie", "https://www.lemonde.fr/economie/rss_full.xml", "presse", "fr"),
    ("Les Echos", "https://services.lesechos.fr/rss/les-echos-finance-marches.xml", "presse", "fr"),
    ("L'Echo", "https://www.lecho.be/rss/marches.xml", "presse", "fr"),
    ("CoinDesk", "https://www.coindesk.com/arc/outboundfeeds/rss/", "crypto", "en"),
];

const KEEP_DAYS: i64 = 14;
const MAX_ITEMS: usize = 2000;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub link: String,
    pub source: String,
    pub kind: String,
    pub lang: String,
    pub ts: i64,
    #[serde(default)]
    pub desc: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct SourceStatus {
    pub name: String,
    pub kind: String,
    pub ok: bool,
    pub last_ok: Option<i64>,
    pub items: usize,
    pub error: String,
}

pub struct News {
    path: PathBuf,
    pub items: Mutex<Vec<Item>>,
    pub status: Mutex<Vec<SourceStatus>>,
}

impl News {
    pub fn open(dir: &str) -> News {
        let path = PathBuf::from(dir).join("news.json");
        let items = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let status = SOURCES
            .iter()
            .map(|(n, _, k, _)| SourceStatus { name: n.to_string(), kind: k.to_string(), ..Default::default() })
            .collect();
        News { path, items: Mutex::new(items), status: Mutex::new(status) }
    }

    fn save(&self, items: &[Item]) {
        if let Ok(s) = serde_json::to_string(items) {
            let tmp = self.path.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &self.path);
            }
        }
    }

    /// Ajoute les nouveaux articles, oublie les plus anciens.
    pub fn merge(&self, fresh: Vec<Item>) {
        let mut items = self.items.lock().unwrap();
        let known: HashSet<String> = items.iter().map(|i| i.id.clone()).collect();
        let now = chrono::Utc::now().timestamp();
        for it in fresh {
            if !known.contains(&it.id) && it.ts > now - KEEP_DAYS * 86400 && it.ts < now + 3600 {
                items.push(it);
            }
        }
        items.retain(|i| i.ts > now - KEEP_DAYS * 86400);
        items.sort_by_key(|i| -i.ts);
        items.truncate(MAX_ITEMS);
        self.save(&items);
    }
}

// ---------------------------------------------------------------------- lecture des flux
pub async fn fetch_all(http: &reqwest::Client, news: &News) {
    let futs = SOURCES.iter().map(|(name, url, kind, lang)| async move {
        let r = async {
            let resp = http.get(*url).send().await.map_err(|e| e.without_url().to_string())?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}", resp.status().as_u16()));
            }
            let body = resp.text().await.map_err(|e| e.without_url().to_string())?;
            if body.len() > 5_000_000 {
                return Err("flux trop volumineux".to_string());
            }
            parse_feed(&body, name, kind, lang)
        }
        .await;
        (*name, r)
    });
    let results = futures_util::future::join_all(futs).await;
    let now = chrono::Utc::now().timestamp();
    let mut all = vec![];
    {
        let mut st = news.status.lock().unwrap();
        for (name, r) in results {
            let Some(s) = st.iter_mut().find(|s| s.name == name) else { continue };
            match r {
                Ok(items) => {
                    s.ok = true;
                    s.last_ok = Some(now);
                    s.items = items.len();
                    s.error.clear();
                    all.extend(items);
                }
                Err(e) => {
                    s.ok = false;
                    s.error = e.chars().take(120).collect();
                }
            }
        }
    }
    news.merge(all);
}

pub fn parse_feed(xml: &str, source: &str, kind: &str, lang: &str) -> Result<Vec<Item>, String> {
    let doc = roxmltree::Document::parse_with_options(xml, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() })
        .map_err(|e| format!("XML illisible ({e})"))?;
    let mut out = vec![];
    for n in doc.descendants().filter(|n| n.is_element() && matches!(n.tag_name().name(), "item" | "entry")) {
        let child = |names: &[&str]| -> Option<String> {
            n.children()
                .filter(|c| c.is_element() && names.contains(&c.tag_name().name()))
                .find_map(|c| c.text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()))
        };
        let Some(title) = child(&["title"]).map(|t| clean(&t, 220)) else { continue };
        let link = child(&["link"])
            .or_else(|| n.children().find(|c| c.tag_name().name() == "link").and_then(|c| c.attribute("href").map(str::to_string)))
            .unwrap_or_default();
        if !(link.starts_with("https://") || link.starts_with("http://")) {
            continue;
        }
        let date = child(&["pubDate", "published", "updated", "date"]).unwrap_or_default();
        let ts = chrono::DateTime::parse_from_rfc2822(&date)
            .or_else(|_| chrono::DateTime::parse_from_rfc3339(&date))
            .map(|d| d.timestamp())
            .unwrap_or_else(|_| chrono::Utc::now().timestamp());
        let desc = child(&["description", "summary"]).map(|d| clean(&d, 260)).unwrap_or_default();
        out.push(Item {
            id: format!("{:x}", fnv(&link)),
            title,
            link,
            source: source.into(),
            kind: kind.into(),
            lang: lang.into(),
            ts,
            desc: if desc == clean(&child(&["title"]).unwrap_or_default(), 260) { String::new() } else { desc },
        });
    }
    Ok(out)
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(1469598103934665603u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211))
}

/// Retire les balises HTML, décode les entités courantes, raccourcit.
fn clean(s: &str, max: usize) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let mut t = out;
    for _ in 0..2 {
        t = t
            .replace("&nbsp;", " ")
            .replace("&#39;", "'")
            .replace("&#039;", "'")
            .replace("&rsquo;", "’")
            .replace("&lsquo;", "‘")
            .replace("&ldquo;", "“")
            .replace("&rdquo;", "”")
            .replace("&quot;", "\"")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&");
    }
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > max {
        let cut: String = t.chars().take(max).collect();
        format!("{}…", cut.rsplit_once(' ').map(|(a, _)| a).unwrap_or(&cut))
    } else {
        t
    }
}

// ---------------------------------------------------------------------- regroupement et classement
const STOP: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "into", "after", "over", "about", "will", "says", "said", "amid", "than", "more",
    "what", "when", "your", "have", "has", "its", "are", "was", "were", "been", "new", "how", "why", "who", "les", "des", "une", "dans",
    "pour", "avec", "sur", "par", "est", "sont", "plus", "aux", "qui", "que", "son", "ses", "leur", "leurs", "mais", "comme", "fait",
    "elle", "ils", "entre", "après", "avant", "selon", "cette", "être", "avoir", "board", "announces", "release", "press",
];

fn words(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 4 && !STOP.contains(w))
        .map(|w| w.trim_end_matches('s').to_string())
        .collect()
}

#[derive(Serialize, Clone, Debug)]
pub struct Story {
    pub title: String,
    pub link: String,
    pub desc: String,
    pub ts: i64,
    pub kind: String,
    pub lang: String,
    /// toutes les sources qui en parlent : (nom, lien)
    pub sources: Vec<(String, String)>,
    /// symboles de la liste de suivi concernés
    pub symbols: Vec<String>,
    pub score: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Day {
    pub date: String,
    pub count: usize,
    pub stories: Vec<Story>,
}

/// `watch` : (symbole, mots-clés qui le désignent)
pub fn digest(items: &[Item], watch: &[(String, Vec<String>)], days: i64, tz_offset: i64, per_day: usize) -> Vec<Day> {
    let now = chrono::Utc::now().timestamp();
    let day_of = |ts: i64| chrono::DateTime::from_timestamp(ts + tz_offset, 0).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
    let mut by_day: HashMap<String, Vec<&Item>> = HashMap::new();
    for it in items.iter().filter(|i| i.ts > now - days * 86400) {
        by_day.entry(day_of(it.ts)).or_default().push(it);
    }
    let mut out: Vec<Day> = by_day
        .into_iter()
        .map(|(date, list)| {
            // regroupement glouton par mots communs
            let mut clusters: Vec<(HashSet<String>, Vec<&Item>)> = vec![];
            let mut sorted = list.clone();
            sorted.sort_by_key(|i| -i.ts);
            for it in sorted {
                let w = words(&it.title);
                let found = clusters.iter_mut().find(|(cw, _)| {
                    let common = cw.intersection(&w).count();
                    let union = cw.union(&w).count().max(1);
                    common >= 3 || (common >= 2 && common as f64 / union as f64 >= 0.25)
                });
                match found {
                    Some((cw, its)) => {
                        cw.extend(w);
                        its.push(it);
                    }
                    None => clusters.push((w, vec![it])),
                }
            }
            let count = list.len();
            let mut stories: Vec<Story> = clusters
                .into_iter()
                .map(|(_, its)| {
                    let mut srcs: Vec<(String, String)> = vec![];
                    for i in &its {
                        if !srcs.iter().any(|(n, _)| n == &i.source) {
                            srcs.push((i.source.clone(), i.link.clone()));
                        }
                    }
                    // article principal : celui qui a un résumé, sinon le plus récent
                    let main = its.iter().find(|i| !i.desc.is_empty()).unwrap_or(&its[0]);
                    let text = its.iter().map(|i| format!("{} {}", i.title, i.desc)).collect::<Vec<_>>().join(" ").to_lowercase();
                    let tokens: HashSet<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
                    let symbols: Vec<String> = watch
                        .iter()
                        .filter(|(_, keys)| keys.iter().any(|k| tokens.contains(k.as_str())))
                        .map(|(s, _)| s.clone())
                        .collect();
                    let score = srcs.len() as f64 * 3.0
                        + if main.kind == "officiel" { 2.0 } else { 0.0 }
                        + symbols.len().min(2) as f64 * 2.0
                        + if main.desc.is_empty() { 0.0 } else { 0.5 };
                    Story {
                        title: main.title.clone(),
                        link: main.link.clone(),
                        desc: main.desc.clone(),
                        ts: its.iter().map(|i| i.ts).max().unwrap_or(main.ts),
                        kind: main.kind.clone(),
                        lang: main.lang.clone(),
                        sources: srcs,
                        symbols,
                        score,
                    }
                })
                .collect();
            stories.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal).then(b.ts.cmp(&a.ts)));
            stories.truncate(per_day);
            Day { date, count, stories }
        })
        .collect();
    out.sort_by(|a, b| b.date.cmp(&a.date));
    out
}

/// Mots-clés d'un symbole de la liste : NVDA -> ["nvda", "nvidia"], BINANCE:BTCEUR -> ["btc", "bitcoin"].
pub fn keys_for(symbol: &str, name: &str) -> Vec<String> {
    let mut k = vec![];
    let base = if let Some(p) = symbol.strip_prefix("BINANCE:") {
        let mut b = p.to_string();
        for q in ["USDT", "USDC", "FDUSD", "EUR", "BTC", "ETH"] {
            if let Some(x) = p.strip_suffix(q) {
                if !x.is_empty() {
                    b = x.to_string();
                    break;
                }
            }
        }
        b
    } else {
        symbol.trim_start_matches('^').split(['-', '.', '=']).next().unwrap_or(symbol).to_string()
    };
    let base = base.to_lowercase();
    if base.len() >= 3 {
        k.push(base.clone());
    }
    let alias: &[(&str, &[&str])] = &[
        ("btc", &["bitcoin"]),
        ("eth", &["ethereum", "ether"]),
        ("sol", &["solana"]),
        ("xrp", &["ripple"]),
        ("gspc", &["s&p", "sp500"]),
        ("ndx", &["nasdaq"]),
        ("dji", &["dow"]),
    ];
    for (b, al) in alias {
        if *b == base {
            k.extend(al.iter().map(|s| s.to_string()));
        }
    }
    // premier mot significatif du nom : « NVIDIA Corporation » -> nvidia
    if let Some(w) = name.split(|c: char| !c.is_alphanumeric()).find(|w| w.len() >= 4) {
        let w = w.to_lowercase();
        if !["bitcoin", "ethereum"].contains(&w.as_str()) || !k.contains(&w) {
            if !["spdr", "ishares", "vanguard", "euro", "dollar", "tether"].contains(&w.as_str()) {
                k.push(w);
            }
        }
    }
    k.sort();
    k.dedup();
    k
}

// ---------------------------------------------------------------------- mode simulé
pub fn mock_items() -> Vec<Item> {
    let now = chrono::Utc::now().timestamp();
    let raw: &[(&str, &str, &str, i64)] = &[
        ("MarketWatch", "Nvidia shares slide as chip export curbs weigh on outlook", "presse", 2),
        ("BBC Business", "Nvidia shares fall after new chip export curbs announced", "presse", 3),
        ("CoinDesk", "Bitcoin falls below $90,000 as leveraged traders unwind positions", "crypto", 4),
        ("MarketWatch", "Bitcoin falls below $90,000, dragging crypto stocks lower", "presse", 5),
        ("Réserve fédérale (Fed)", "Federal Reserve issues FOMC statement on interest rates", "officiel", 6),
        ("Le Monde Économie", "La BCE maintient ses taux directeurs inchangés", "presse", 26),
        ("BCE", "Monetary policy decisions: key interest rates unchanged", "officiel", 27),
        ("SEC", "SEC charges investment adviser with misleading investors", "officiel", 30),
        ("MarketWatch", "Apple unveils new services bundle; analysts weigh impact", "presse", 50),
    ];
    raw.iter()
        .enumerate()
        .map(|(i, (src, t, k, h))| Item {
            id: format!("mock{i}"),
            title: t.to_string(),
            link: format!("https://example.com/article/{i}"),
            source: src.to_string(),
            kind: k.to_string(),
            lang: if src.starts_with("Le Monde") { "fr".into() } else { "en".into() },
            ts: now - h * 3600,
            desc: format!("Résumé fourni par la source pour l'article {i}."),
        })
        .collect()
}

pub fn spawn_loop(news: std::sync::Arc<News>, mock: bool) {
    tokio::spawn(async move {
        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (compatible; NidPie/1.0; lecteur RSS personnel)")
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap();
        let mut tick = tokio::time::interval(Duration::from_secs(30 * 60));
        loop {
            tick.tick().await;
            if mock {
                news.merge(mock_items());
                let mut st = news.status.lock().unwrap();
                for s in st.iter_mut() {
                    s.ok = true;
                    s.last_ok = Some(chrono::Utc::now().timestamp());
                }
            } else {
                fetch_all(&http, &news).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flux_et_regroupement() {
        let rss = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>T</title>
            <item><title>Bitcoin &amp; ether slide</title><link>https://a.example/1</link><pubDate>Sat, 05 Dec 2026 02:11:09 +0000</pubDate><description>&lt;p&gt;Prices &amp;amp; more&lt;/p&gt;</description></item>
            <item><title>Bad</title><link>javascript:alert(1)</link></item></channel></rss>"#;
        let it = parse_feed(rss, "S", "presse", "en").unwrap();
        assert_eq!(it.len(), 1);
        assert_eq!(it[0].title, "Bitcoin & ether slide");
        assert_eq!(it[0].desc, "Prices & more");
        let d = digest(&mock_items(), &[("BINANCE:BTCEUR".into(), keys_for("BINANCE:BTCEUR", "Bitcoin / Euro")), ("NVDA".into(), keys_for("NVDA", "NVIDIA Corporation"))], 7, 0, 10);
        let all: Vec<&Story> = d.iter().flat_map(|x| &x.stories).collect();
        let nv = all.iter().find(|s| s.title.contains("Nvidia")).unwrap();
        assert_eq!(nv.sources.len(), 2, "les deux articles Nvidia forment un seul sujet");
        assert!(nv.symbols.contains(&"NVDA".to_string()));
        assert!(all.iter().any(|s| s.symbols.contains(&"BINANCE:BTCEUR".to_string())));
    }
}
