//! Vigie — serveur personnel de suivi de marchés (cryptos, actions, indices).
//! Sert le site web, stocke liste de suivi / dessins / alarmes, surveille les prix
//! et envoie les alertes sur Telegram.
mod market;
mod store;

use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use market::Market;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc, time::Duration};
use store::{Alarm, Group, Position, Store, WatchItem, new_id, now};
use tower_http::{compression::CompressionLayer, cors::CorsLayer, services::{ServeDir, ServeFile}};

#[derive(Clone)]
struct AppState {
    data_dir: Arc<String>,
    store: Arc<Store>,
    market: Arc<Market>,
    http: reqwest::Client,
    code: Arc<String>,
}

type ApiResult = Result<Json<Value>, (StatusCode, Json<Value>)>;

fn err(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<Value>) {
    (status, Json(json!({ "error": msg.into() })))
}

#[tokio::main]
async fn main() {
    let data_dir = std::env::var("VIGIE_DATA").unwrap_or_else(|_| "./data".into());
    let web_dir = std::env::var("VIGIE_WEB").unwrap_or_else(|_| "./web".into());
    let dl_dir = std::env::var("VIGIE_DOWNLOADS").unwrap_or_else(|_| "./downloads".into());
    let port: u16 = std::env::var("VIGIE_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8420);
    let mock = std::env::var("VIGIE_MOCK").map(|v| v == "1").unwrap_or(false);

    let store = Arc::new(Store::open(&data_dir));

    // Code d'accès : variable VIGIE_CODE, sinon code généré et mémorisé
    let code = {
        let mut d = store.data.write().await;
        let env_code = std::env::var("VIGIE_CODE").unwrap_or_default().trim().to_string();
        if !env_code.is_empty() {
            env_code
        } else {
            if d.access_code.is_empty() {
                use rand::Rng;
                d.access_code = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000));
                store.save(&mut d);
            }
            d.access_code.clone()
        }
    };

    let state = AppState {
        data_dir: Arc::new(data_dir.clone()),
        store: store.clone(),
        market: Arc::new(Market::new(mock)),
        http: reqwest::Client::builder().timeout(Duration::from_secs(15)).build().unwrap(),
        code: Arc::new(code.clone()),
    };

    tokio::spawn(alarm_loop(state.clone()));

    let api = Router::new()
        .route("/auth/check", get(auth_check))
        .route("/portfolio", get(get_portfolio).put(put_portfolio))
        .route("/notes", get(get_note).put(put_note))
        .route("/search", get(search))
        .route("/candles", get(candles))
        .route("/quotes", get(quotes))
        .route("/watchlist", get(get_watchlist).put(put_watchlist))
        .route("/groups", get(get_groups).put(put_groups))
        .route("/alarms", get(get_alarms).post(add_alarm))
        .route("/alarms/{id}", axum::routing::delete(delete_alarm))
        .route("/alarms/{id}/reactivate", post(reactivate_alarm))
        .route("/drawings", get(get_drawings).put(put_drawings))
        .route("/telegram", get(get_telegram).put(put_telegram))
        .route("/telegram/detect", post(detect_telegram))
        .route("/telegram/test", post(test_telegram))
        .route("/revision", get(revision))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth))
        .route("/ping", get(|| async { Json(json!({ "ok": true, "app": "vigie", "version": version(), "build_date": build_date() })) }))
        .route("/logo", get(logo));

    let index = format!("{web_dir}/index.html");
    let app = Router::new()
        .nest("/api", api)
        .nest_service("/download", ServeDir::new(&dl_dir))
        .fallback_service(ServeDir::new(&web_dir).fallback(ServeFile::new(index)))
        .layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .with_state(state);

    println!("==============================================");
    println!(" Vigie (version {}) démarré sur le port {port}{}", version(), if mock { "  (MODE SIMULÉ)" } else { "" });
    println!(" Code d'accès : {code}");
    println!("==============================================");
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await.expect("port occupé");
    axum::serve(listener, app).await.unwrap();
}

async fn auth_check(State(st): State<AppState>) -> Json<Value> {
    let lang = st.store.data.read().await.telegram.lang.clone();
    Json(json!({ "ok": true, "version": version(), "build_date": build_date(), "lang": if lang.is_empty() { "fr".to_string() } else { lang } }))
}

fn build_date() -> String {
    std::env::var("VIGIE_BUILD_DATE").unwrap_or_default()
}

fn version() -> String {
    std::env::var("VIGIE_VERSION").unwrap_or_else(|_| "dev".into())
}

// -------------------------------------------------------------------- authentification
async fn auth(State(st): State<AppState>, headers: HeaderMap, req: Request, next: Next) -> Response {
    let header = headers.get("x-vigie-code").and_then(|v| v.to_str().ok()).map(str::to_string);
    let query = req.uri().query().and_then(|q| {
        q.split('&').find_map(|kv| kv.strip_prefix("code=").map(|v| v.to_string()))
    });
    let given = header.or(query).unwrap_or_default();
    if given.trim() == st.code.as_str() {
        next.run(req).await
    } else {
        (StatusCode::UNAUTHORIZED, Json(json!({ "error": "code d'accès invalide" }))).into_response()
    }
}

// -------------------------------------------------------------------- marché
#[derive(Deserialize)]
struct SearchQ {
    q: String,
}
async fn search(State(st): State<AppState>, Query(q): Query<SearchQ>) -> Json<Value> {
    Json(json!(st.market.search(&q.q).await))
}

#[derive(Deserialize)]
struct CandlesQ {
    symbol: String,
    #[serde(default)]
    tf: String,
    /// pour charger l'historique plus ancien (timestamp en secondes)
    #[serde(default)]
    before: Option<i64>,
}
async fn candles(State(st): State<AppState>, Query(q): Query<CandlesQ>) -> ApiResult {
    st.market
        .candles(&q.symbol, &q.tf, q.before)
        .await
        .map(|c| Json(json!(*c)))
        .map_err(|e| err(StatusCode::BAD_GATEWAY, e))
}

#[derive(Deserialize)]
struct QuotesQ {
    symbols: String,
}
async fn quotes(State(st): State<AppState>, Query(q): Query<QuotesQ>) -> Json<Value> {
    let syms: Vec<String> = q.symbols.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(60).collect();
    Json(json!(st.market.quotes(&syms).await))
}

// -------------------------------------------------------------------- liste de suivi
async fn get_watchlist(State(st): State<AppState>) -> Json<Value> {
    Json(json!(st.store.data.read().await.watchlist))
}
async fn put_watchlist(State(st): State<AppState>, Json(list): Json<Vec<WatchItem>>) -> Json<Value> {
    let mut d = st.store.data.write().await;
    d.watchlist = list;
    st.store.save(&mut d);
    Json(json!(d.watchlist))
}

async fn get_groups(State(st): State<AppState>) -> Json<Value> {
    Json(json!(st.store.data.read().await.groups))
}
async fn put_groups(State(st): State<AppState>, Json(list): Json<Vec<Group>>) -> Json<Value> {
    let mut d = st.store.data.write().await;
    d.groups = list;
    let ids: Vec<String> = d.groups.iter().map(|g| g.id.clone()).collect();
    for w in d.watchlist.iter_mut() {
        if !w.group.is_empty() && !ids.contains(&w.group) {
            w.group.clear();
        }
    }
    st.store.save(&mut d);
    Json(json!(d.groups))
}

// -------------------------------------------------------------------- logos (sans code : simples images)
async fn logo(State(st): State<AppState>, Query(q): Query<SymQ>) -> Response {
    match st.market.logo(&q.symbol, &st.data_dir).await {
        Some((bytes, mime)) => (
            [(axum::http::header::CONTENT_TYPE, mime), (axum::http::header::CACHE_CONTROL, "public, max-age=604800".to_string())],
            bytes,
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, [(axum::http::header::CACHE_CONTROL, "public, max-age=86400")]).into_response(),
    }
}

// -------------------------------------------------------------------- alarmes
async fn get_alarms(State(st): State<AppState>) -> Json<Value> {
    let d = st.store.data.read().await;
    Json(json!({ "revision": d.revision, "alarms": d.alarms }))
}

#[derive(Deserialize)]
struct NewAlarm {
    symbol: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    price: f64,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    pct: Option<f64>,
    #[serde(default)]
    direction: Option<String>,
    #[serde(default)]
    note: Option<String>,
}
async fn add_alarm(State(st): State<AppState>, Json(a): Json<NewAlarm>) -> ApiResult {
    if a.kind.as_deref() == Some("pct") {
        let pct = a.pct.filter(|p| p.is_finite() && *p > 0.0).ok_or_else(|| err(StatusCode::BAD_REQUEST, "pourcentage invalide"))?;
        let dir = match a.direction.as_deref() { Some("up") => "up", Some("down") => "down", _ => "both" };
        let name = if a.name.is_empty() { a.symbol.clone() } else { a.name };
        let alarm = Alarm {
            id: new_id(), symbol: a.symbol, name, price: 0.0, direction: dir.into(), kind: "pct".into(), pct: Some(pct),
            active: true, created_at: now(), triggered_at: None, triggered_price: None,
            note: a.note.filter(|n| !n.trim().is_empty()),
        };
        let mut d = st.store.data.write().await;
        d.alarms.push(alarm.clone());
        st.store.save(&mut d);
        return Ok(Json(json!(alarm)));
    }
    if !(a.price.is_finite() && a.price > 0.0) {
        return Err(err(StatusCode::BAD_REQUEST, "prix invalide"));
    }
    // Le sens est déduit du prix actuel
    let q = st.market.quotes(std::slice::from_ref(&a.symbol)).await;
    let current = q.get(&a.symbol).map(|q| q.price);
    let direction = match current {
        Some(p) if a.price < p => "below",
        _ => "above",
    };
    let name = if a.name.is_empty() { q.get(&a.symbol).map(|q| q.name.clone()).unwrap_or(a.symbol.clone()) } else { a.name };
    let alarm = Alarm {
        id: new_id(),
        symbol: a.symbol,
        name,
        price: a.price,
        direction: direction.into(),
        kind: "price".into(),
        pct: None,
        active: true,
        created_at: now(),
        triggered_at: None,
        triggered_price: None,
        note: a.note.filter(|n| !n.trim().is_empty()),
    };
    let mut d = st.store.data.write().await;
    d.alarms.push(alarm.clone());
    st.store.save(&mut d);
    Ok(Json(json!(alarm)))
}

async fn delete_alarm(State(st): State<AppState>, Path(id): Path<String>) -> Json<Value> {
    let mut d = st.store.data.write().await;
    d.alarms.retain(|a| a.id != id);
    st.store.save(&mut d);
    Json(json!({ "ok": true }))
}

async fn reactivate_alarm(State(st): State<AppState>, Path(id): Path<String>) -> ApiResult {
    let symbol = {
        let d = st.store.data.read().await;
        d.alarms.iter().find(|a| a.id == id).map(|a| a.symbol.clone())
    }
    .ok_or_else(|| err(StatusCode::NOT_FOUND, "alarme introuvable"))?;
    let current = st.market.quotes(std::slice::from_ref(&symbol)).await.get(&symbol).map(|q| q.price);
    let mut d = st.store.data.write().await;
    if let Some(a) = d.alarms.iter_mut().find(|a| a.id == id) {
        a.active = true;
        a.triggered_at = None;
        a.triggered_price = None;
        if let (Some(p), true) = (current, a.kind == "price") {
            a.direction = if a.price < p { "below".into() } else { "above".into() };
        }
    }
    st.store.save(&mut d);
    Ok(Json(json!({ "ok": true })))
}

async fn revision(State(st): State<AppState>) -> Json<Value> {
    Json(json!({ "revision": st.store.data.read().await.revision }))
}

// -------------------------------------------------------------------- portefeuille & notes
async fn get_portfolio(State(st): State<AppState>) -> Json<Value> {
    Json(json!(st.store.data.read().await.positions))
}
async fn put_portfolio(State(st): State<AppState>, Json(list): Json<Vec<Position>>) -> Json<Value> {
    let mut d = st.store.data.write().await;
    d.positions = list.into_iter().filter(|p| p.qty.is_finite()).collect();
    st.store.save(&mut d);
    Json(json!(d.positions))
}
async fn get_note(State(st): State<AppState>, Query(q): Query<SymQ>) -> Json<Value> {
    let d = st.store.data.read().await;
    Json(json!({ "text": d.notes.get(&q.symbol).cloned().unwrap_or_default() }))
}
#[derive(Deserialize)]
struct NoteBody {
    text: String,
}
async fn put_note(State(st): State<AppState>, Query(q): Query<SymQ>, Json(b): Json<NoteBody>) -> Json<Value> {
    let mut d = st.store.data.write().await;
    if b.text.trim().is_empty() {
        d.notes.remove(&q.symbol);
    } else {
        d.notes.insert(q.symbol, b.text.chars().take(20000).collect());
    }
    st.store.save(&mut d);
    Json(json!({ "ok": true }))
}

// -------------------------------------------------------------------- dessins
#[derive(Deserialize)]
struct SymQ {
    symbol: String,
}
async fn get_drawings(State(st): State<AppState>, Query(q): Query<SymQ>) -> Json<Value> {
    let d = st.store.data.read().await;
    Json(d.drawings.get(&q.symbol).cloned().unwrap_or(json!([])))
}
async fn put_drawings(State(st): State<AppState>, Query(q): Query<SymQ>, Json(v): Json<Value>) -> Json<Value> {
    let mut d = st.store.data.write().await;
    if v.as_array().map(|a| a.is_empty()).unwrap_or(true) {
        d.drawings.remove(&q.symbol);
    } else {
        d.drawings.insert(q.symbol, v);
    }
    st.store.save(&mut d);
    Json(json!({ "ok": true }))
}

// -------------------------------------------------------------------- Telegram
async fn get_telegram(State(st): State<AppState>) -> Json<Value> {
    let d = st.store.data.read().await;
    let t = &d.telegram;
    let hint = if t.token.len() > 10 { format!("{}…{}", &t.token[..6], &t.token[t.token.len() - 4..]) } else { String::new() };
    Json(json!({ "configured": !t.token.is_empty() && !t.chat_id.is_empty(), "token_hint": hint, "chat_id": t.chat_id }))
}

#[derive(Deserialize)]
struct TgPut {
    token: Option<String>,
    chat_id: Option<String>,
    lang: Option<String>,
}
async fn put_telegram(State(st): State<AppState>, Json(p): Json<TgPut>) -> Json<Value> {
    {
        let mut d = st.store.data.write().await;
        if let Some(t) = p.token.filter(|t| !t.trim().is_empty()) {
            d.telegram.token = t.trim().to_string();
        }
        if let Some(c) = p.chat_id {
            d.telegram.chat_id = c.trim().to_string();
        }
        if let Some(l) = p.lang.filter(|l| l == "fr" || l == "en") {
            d.telegram.lang = l;
        }
        st.store.save(&mut d);
    }
    get_telegram(State(st)).await
}

async fn detect_telegram(State(st): State<AppState>) -> ApiResult {
    let token = st.store.data.read().await.telegram.token.clone();
    if token.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "enregistrez d'abord le jeton du bot"));
    }
    let v: Value = st
        .http
        .get(format!("https://api.telegram.org/bot{token}/getUpdates"))
        .send()
        .await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, e.to_string()))?
        .json()
        .await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, e.to_string()))?;
    if v["ok"] != true {
        return Err(err(StatusCode::BAD_REQUEST, "jeton refusé par Telegram"));
    }
    let chat = v["result"]
        .as_array()
        .and_then(|r| r.iter().rev().find_map(|u| u["message"]["chat"].as_object().cloned()))
        .ok_or_else(|| err(StatusCode::NOT_FOUND, "aucun message reçu : envoyez /start à votre bot puis réessayez"))?;
    let id = chat.get("id").map(|i| i.to_string()).unwrap_or_default();
    let name = chat.get("first_name").and_then(|n| n.as_str()).unwrap_or("").to_string();
    {
        let mut d = st.store.data.write().await;
        d.telegram.chat_id = id.clone();
        st.store.save(&mut d);
    }
    Ok(Json(json!({ "chat_id": id, "name": name })))
}

async fn test_telegram(State(st): State<AppState>) -> ApiResult {
    let en = st.store.data.read().await.telegram.lang == "en";
    send_telegram(&st, if en { "✅ <b>Vigie</b> is connected. Your price alerts will arrive here." } else { "✅ <b>Vigie</b> est bien connecté. Vos alertes de prix arriveront ici." })
        .await
        .map(|_| Json(json!({ "ok": true })))
        .map_err(|e| err(StatusCode::BAD_GATEWAY, e))
}

async fn send_telegram(st: &AppState, text: &str) -> Result<(), String> {
    let tg = st.store.data.read().await.telegram.clone();
    if tg.token.is_empty() || tg.chat_id.is_empty() {
        return Err("Telegram n'est pas configuré".into());
    }
    let r = st
        .http
        .post(format!("https://api.telegram.org/bot{}/sendMessage", tg.token))
        .json(&json!({ "chat_id": tg.chat_id, "text": text, "parse_mode": "HTML" }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if r.status().is_success() { Ok(()) } else { Err(format!("Telegram a répondu {}", r.status())) }
}

// -------------------------------------------------------------------- surveillance des alarmes
pub fn fmt_price(p: f64) -> String {
    let dec = if p >= 1000.0 { 0 } else if p >= 1.0 { 2 } else { 6 };
    let s = format!("{p:.dec$}");
    let (int, frac) = s.split_once('.').map(|(a, b)| (a.to_string(), Some(b.to_string()))).unwrap_or((s.clone(), None));
    let neg = int.starts_with('-');
    let digits: Vec<char> = int.trim_start_matches('-').chars().collect();
    let mut grouped = String::new();
    for (i, c) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(' ');
        }
        grouped.push(*c);
    }
    format!("{}{}{}", if neg { "-" } else { "" }, grouped, frac.map(|f| format!(",{f}")).unwrap_or_default())
}

fn cur_symbol(c: &str) -> &str {
    match c {
        "EUR" => "€",
        "USD" => "$",
        "GBP" => "£",
        other => other,
    }
}

async fn alarm_loop(st: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(20));
    loop {
        tick.tick().await;
        let symbols: Vec<String> = {
            let d = st.store.data.read().await;
            let mut s: Vec<String> = d.alarms.iter().filter(|a| a.active).map(|a| a.symbol.clone()).collect();
            s.sort();
            s.dedup();
            s
        };
        if symbols.is_empty() {
            continue;
        }
        let quotes = st.market.quotes(&symbols).await;
        let mut fired: Vec<(Alarm, f64, String, f64)> = vec![];
        {
            let mut d = st.store.data.write().await;
            let t = now();
            for a in d.alarms.iter_mut().filter(|a| a.active) {
                let Some(q) = quotes.get(&a.symbol) else { continue };
                let hit = if a.kind == "pct" {
                    let p = a.pct.unwrap_or(f64::MAX);
                    match a.direction.as_str() {
                        "up" => q.change_pct >= p,
                        "down" => q.change_pct <= -p,
                        _ => q.change_pct.abs() >= p,
                    }
                } else if a.direction == "above" {
                    q.price >= a.price
                } else {
                    q.price <= a.price
                };
                if hit {
                    a.active = false;
                    a.triggered_at = Some(t);
                    a.triggered_price = Some(q.price);
                    fired.push((a.clone(), q.price, q.currency.clone(), q.change_pct));
                }
            }
            if !fired.is_empty() {
                st.store.save(&mut d);
            }
        }
        let en = st.store.data.read().await.telegram.lang == "en";
        let mut grouped: HashMap<String, Vec<String>> = HashMap::new();
        for (a, p, cur, chg) in fired {
            let c = cur_symbol(&cur);
            let note = a.note.as_deref().map(|n| format!("\n📝 {n}")).unwrap_or_default();
            let msg = if a.kind == "pct" {
                let arrow = if chg >= 0.0 { "📈" } else { "📉" };
                if en {
                    format!("🔔 <b>{}</b> {arrow} moved <b>{:+.2}%</b> (threshold ±{}%)\nCurrent price: {} {c}{note}", a.name, chg, a.pct.unwrap_or(0.0), fmt_price(p))
                } else {
                    format!(
                        "🔔 <b>{}</b> {arrow} bouge de <b>{:+.2} %</b> (seuil ±{} %)\nPrix actuel : {} {c}{note}",
                        a.name, chg, a.pct.unwrap_or(0.0), fmt_price(p)
                    )
                }
            } else {
                let verb = match (en, a.direction == "above") {
                    (true, true) => "📈 went above",
                    (true, false) => "📉 fell below",
                    (false, true) => "📈 a dépassé",
                    (false, false) => "📉 est passé sous",
                };
                let label = if en { "Current price:" } else { "Prix actuel :" };
                format!("🔔 <b>{}</b> {verb} <b>{} {c}</b>\n{label} {} {c}{note}", a.name, fmt_price(a.price), fmt_price(p))
            };
            println!("[alarme] {} {} {}", a.symbol, a.direction, a.price);
            grouped.entry(a.symbol.clone()).or_default().push(msg);
        }
        for msgs in grouped.values() {
            for m in msgs {
                if let Err(e) = send_telegram(&st, m).await {
                    println!("[telegram] {e}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fmt_price;
    #[test]
    fn prix() {
        assert_eq!(fmt_price(98450.7), "98 451");
        assert_eq!(fmt_price(512.345), "512,35");
        assert_eq!(fmt_price(1234567.0), "1 234 567");
    }
}
