//! Nettoyage commun de tout ce qui arrive du navigateur ou d'un fichier de sauvegarde :
//! formats vérifiés, textes bornés, nombre d'éléments plafonné par compte.
//! Utilisé par chaque enregistrement (PUT) ET par la restauration, pour qu'aucun chemin ne le contourne.

use crate::store::{self, Alarm, Data, Group, PlatformInfo, Position, Snapshot, VirtualPf, WatchItem};
use crate::wallets;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// Plafonds par compte (largement au-dessus d'un usage normal, assez bas pour protéger le serveur).
pub const MAX_WATCH: usize = 500;
pub const MAX_GROUPS: usize = 100;
pub const MAX_ALARMS: usize = 500;
pub const MAX_POSITIONS: usize = 200;
pub const MAX_WALLETS: usize = 60; // adresses suivies, toutes positions confondues
pub const MAX_XPUB: usize = 5; // clés publiques étendues (chacune = jusqu'à des centaines de lectures)
pub const MAX_NOTES: usize = 300;
pub const MAX_NOTE_CHARS: usize = 20_000;
pub const MAX_DRAWINGS: usize = 300;
pub const MAX_DRAWING_BYTES: usize = 64 * 1024;
pub const MAX_HISTORY: usize = 5_000;
/// Taille maximale du fichier d'un compte, une fois sérialisé.
pub const MAX_ACCOUNT_BYTES: usize = 8 * 1024 * 1024;

/// Texte libre : sans caractères de contrôle, tronqué.
pub fn text(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control() || *c == '\n').take(n).collect::<String>().trim().to_string()
}
/// Symbole de cours (BINANCE:BTCEUR, ^GSPC, EURUSD=X, BRK-B…).
pub fn symbol(s: &str) -> String {
    s.trim().chars().filter(|c| c.is_ascii_alphanumeric() || ":._-=^/&".contains(*c)).take(40).collect()
}
/// Identifiant interne (lettres, chiffres, - et _).
pub fn id(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect()
}
fn date(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect()
}
fn finite_pos(x: f64) -> bool {
    x.is_finite() && x >= 0.0
}

pub fn watchlist(list: Vec<WatchItem>) -> Vec<WatchItem> {
    let mut seen = HashSet::new();
    list.into_iter()
        .filter_map(|mut w| {
            w.symbol = symbol(&w.symbol);
            w.name = text(&w.name, 120);
            w.group = id(&w.group);
            w.flag = w.flag.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '#').take(20).collect();
            (!w.symbol.is_empty() && seen.insert(w.symbol.clone())).then_some(w)
        })
        .take(MAX_WATCH)
        .collect()
}

pub fn groups(list: Vec<Group>) -> Vec<Group> {
    let mut seen = HashSet::new();
    list.into_iter()
        .filter_map(|mut g| {
            g.id = id(&g.id);
            g.name = text(&g.name, 60);
            (!g.id.is_empty() && seen.insert(g.id.clone())).then_some(g)
        })
        .take(MAX_GROUPS)
        .collect()
}

pub fn alarm(mut a: Alarm) -> Option<Alarm> {
    a.id = id(&a.id);
    a.symbol = symbol(&a.symbol);
    a.name = text(&a.name, 120);
    if a.id.is_empty() || a.symbol.is_empty() || !finite_pos(a.price) {
        return None;
    }
    match a.kind.as_str() {
        "price" => {
            if !matches!(a.direction.as_str(), "above" | "below") || a.price <= 0.0 {
                return None;
            }
            a.pct = None;
        }
        "pct" => {
            if !matches!(a.direction.as_str(), "up" | "down" | "both") || !a.pct.is_some_and(|p| p.is_finite() && p > 0.0 && p <= 1000.0) {
                return None;
            }
        }
        _ => return None,
    }
    a.triggered_price = a.triggered_price.filter(|p| p.is_finite());
    a.note = a.note.map(|n| text(&n, 500)).filter(|n| !n.is_empty());
    Some(a)
}
pub fn alarms(list: Vec<Alarm>) -> Vec<Alarm> {
    let mut seen = HashSet::new();
    list.into_iter().filter_map(alarm).filter(|a| seen.insert(a.id.clone())).take(MAX_ALARMS).collect()
}

/// Positions : opérations et adresses vérifiées ; le dernier solde lu reste celui du serveur (`old`).
pub fn positions(list: Vec<Position>, old: &HashMap<String, store::Wallet>) -> Vec<Position> {
    let (mut nwallets, mut nxpub) = (0usize, 0usize);
    list.into_iter()
        .filter(|p| p.qty.is_finite())
        .take(MAX_POSITIONS)
        .filter_map(|mut p| {
            p.symbol = symbol(&p.symbol);
            p.id = id(&p.id);
            if p.symbol.is_empty() || p.id.is_empty() {
                return None;
            }
            p.note = text(&p.note, 500);
            p.platform = text(&p.platform, 40);
            p.name = text(&p.name, 120);
            p.ops = std::mem::take(&mut p.ops)
                .into_iter()
                .filter(|o| o.qty.is_finite() && o.qty > 0.0 && matches!(o.kind.as_str(), "buy" | "sell" | "start"))
                .filter(|o| o.price.is_none_or(finite_pos) && o.fee.is_none_or(finite_pos))
                .take(2000)
                .map(|mut o| {
                    o.id = id(&o.id);
                    o.date = date(&o.date);
                    o.platform = text(&o.platform, 40);
                    o.note = text(&o.note, 300);
                    o
                })
                .collect();
            p.wallets = std::mem::take(&mut p.wallets)
                .into_iter()
                .filter(|w| wallets::asset(&w.chain, &w.asset).is_some() && wallets::valid_address(&w.chain, &w.address))
                .take(20)
                .filter(|w| {
                    let x = ["xpub", "ypub", "zpub"].iter().any(|p| w.address.trim().starts_with(p));
                    if x {
                        nxpub += 1;
                    }
                    nwallets += 1;
                    nwallets <= MAX_WALLETS && (!x || nxpub <= MAX_XPUB)
                })
                .map(|mut w| {
                    w.id = w.id.chars().filter(|c| c.is_ascii_alphanumeric()).take(40).collect();
                    w.address = w.address.trim().to_string();
                    match old.get(&w.id) {
                        Some(o) if o.address == w.address && o.chain == w.chain && o.asset == w.asset => {
                            w.last = o.last;
                            w.checked = o.checked;
                            w.error = o.error.clone();
                        }
                        _ => {
                            w.last = None;
                            w.checked = 0;
                            w.error.clear();
                        }
                    }
                    w
                })
                .collect();
            // ordre chronologique (le solde de départ, sans date, en premier)
            p.ops.sort_by(|a, b| a.date.cmp(&b.date));
            p.apply_ops();
            // adresses suivies : la quantité est celle lue sur la blockchain
            if !p.wallets.is_empty() && p.wallets.iter().all(|w| w.last.is_some()) {
                p.qty = (p.wallets.iter().map(|w| w.last.unwrap_or(0.0)).sum::<f64>() * 1e10).round() / 1e10;
            }
            Some(p)
        })
        .collect()
}

pub fn platforms(map: HashMap<String, PlatformInfo>) -> HashMap<String, PlatformInfo> {
    map.into_iter()
        .map(|(k, mut v)| {
            v.memo = text(&v.memo, 5000);
            v.every_days = v.every_days.min(366);
            v.last_check = date(&v.last_check);
            (text(&k, 40), v)
        })
        .filter(|(k, _)| !k.is_empty())
        .take(60)
        .collect()
}

pub fn virtuals(list: Vec<VirtualPf>) -> Vec<VirtualPf> {
    let mut seen = HashSet::new();
    list.into_iter().filter_map(|v| v.sanitize()).filter(|v| seen.insert(v.id.clone())).take(20).collect()
}

/// Un dessin : tableau JSON de taille bornée.
pub fn drawing(v: &Value) -> bool {
    v.is_array() && serde_json::to_vec(v).map(|b| b.len() <= MAX_DRAWING_BYTES).unwrap_or(false)
}

pub fn telegram_token_ok(t: &str) -> bool {
    t.len() <= 100 && t.contains(':') && t.chars().all(|c| c.is_ascii_alphanumeric() || ":_-".contains(c))
}
pub fn telegram_chat_ok(c: &str) -> bool {
    c.len() <= 32 && c.chars().all(|c| c.is_ascii_alphanumeric() || "-_@".contains(c))
}
pub fn taostats_key_ok(k: &str) -> bool {
    k.len() <= 200 && k.chars().all(|c| c.is_ascii_graphic())
}

/// Toutes les données d'un compte (restauration d'une sauvegarde).
pub fn data(mut d: Data, old_wallets: &HashMap<String, store::Wallet>) -> Data {
    d.watchlist = watchlist(std::mem::take(&mut d.watchlist));
    d.groups = groups(std::mem::take(&mut d.groups));
    let gids: HashSet<String> = d.groups.iter().map(|g| g.id.clone()).collect();
    for w in d.watchlist.iter_mut() {
        if !gids.contains(&w.group) {
            w.group.clear();
        }
    }
    d.alarms = alarms(std::mem::take(&mut d.alarms));
    d.positions = positions(std::mem::take(&mut d.positions), old_wallets);
    d.platforms = platforms(std::mem::take(&mut d.platforms));
    d.virtuals = virtuals(std::mem::take(&mut d.virtuals));
    d.notes = std::mem::take(&mut d.notes)
        .into_iter()
        .map(|(k, v)| (symbol(&k), v.chars().take(MAX_NOTE_CHARS).collect::<String>()))
        .filter(|(k, v)| !k.is_empty() && !v.trim().is_empty())
        .take(MAX_NOTES)
        .collect();
    d.drawings = std::mem::take(&mut d.drawings).into_iter().map(|(k, v)| (symbol(&k), v)).filter(|(k, v)| !k.is_empty() && drawing(v)).take(MAX_DRAWINGS).collect();
    d.portfolio_history = std::mem::take(&mut d.portfolio_history)
        .into_iter()
        .filter_map(|mut s: Snapshot| {
            s.date = date(&s.date);
            s.cost = s.cost.filter(|c| c.is_finite());
            (s.date.len() == 10 && s.value.is_finite()).then_some(s)
        })
        .take(MAX_HISTORY)
        .collect();
    if !telegram_token_ok(&d.telegram.token) {
        d.telegram.token.clear();
    }
    if !telegram_chat_ok(&d.telegram.chat_id) {
        d.telegram.chat_id.clear();
    }
    if d.telegram.lang != "fr" && d.telegram.lang != "en" {
        d.telegram.lang.clear();
    }
    if !taostats_key_ok(&d.taostats_key) {
        d.taostats_key.clear();
    }
    d
}

/// Le compte tient-il encore dans la taille maximale ?
pub fn fits(d: &Data) -> bool {
    serde_json::to_vec(d).map(|b| b.len() <= MAX_ACCOUNT_BYTES).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restauration_nettoyee() {
        let raw = serde_json::json!({
            "alarms": [
                { "id": "x\"><b>inj</b>", "symbol": "BTC", "name": "n", "price": 1.0, "direction": "above", "kind": "price", "active": true, "created_at": 0 },
                { "id": "ok1", "symbol": "BINANCE:BTCEUR", "name": "n", "price": 1.0, "direction": "evil", "kind": "price", "active": true, "created_at": 0 },
                { "id": "ok2", "symbol": "BINANCE:BTCEUR", "name": "n", "price": 1.0, "direction": "above", "kind": "price", "active": true, "created_at": 0 }
            ],
            "positions": [{ "id": "p1", "symbol": "BINANCE:BTCEUR", "name": "b", "qty": 1.0,
                "wallets": [{ "id": "w1", "chain": "evil", "asset": "native", "address": "http://127.0.0.1/" }] }],
            "notes": { "<script>": "x", "BINANCE:BTCEUR": "ok" },
            "drawings": { "A": "pas un tableau", "B": [1, 2] },
            "telegram": { "token": "http://evil/", "chat_id": "1", "lang": "xx" },
            "taostats_key": "clé avec espaces"
        });
        let d: Data = serde_json::from_value(raw).unwrap();
        let d = data(d, &HashMap::new());
        // id piégé → filtré jusqu'aux caractères sûrs ; sens inconnu → alarme écartée
        assert_eq!(d.alarms.len(), 2);
        assert!(d.alarms.iter().all(|a| a.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')));
        assert!(d.positions[0].wallets.is_empty());
        assert!(d.notes.contains_key("script") && d.notes.contains_key("BINANCE:BTCEUR"));
        assert_eq!(d.drawings.len(), 1);
        assert!(d.telegram.token.is_empty() && d.telegram.lang.is_empty());
        assert!(d.taostats_key.is_empty());
    }

    #[test]
    fn plafonds() {
        let w: Vec<WatchItem> = (0..2000).map(|i| WatchItem { symbol: format!("S{i}"), name: "n".into(), group: String::new(), flag: String::new(), fav: false }).collect();
        assert_eq!(watchlist(w).len(), MAX_WATCH);
        assert!(!drawing(&Value::Array(vec![Value::String("x".repeat(MAX_DRAWING_BYTES)); 1])));
    }
}
