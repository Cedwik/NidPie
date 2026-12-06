//! NidPie — serveur personnel de suivi de marchés (cryptos, actions, indices).
//! Sert le site web, stocke liste de suivi / dessins / alarmes, surveille les prix
//! et envoie les alertes sur Telegram.
mod market;
mod news;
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
use store::{Alarm, Group, PlatformInfo, Position, Snapshot, Store, WatchItem, new_id, now};
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;
use std::time::Instant;
use axum::extract::ConnectInfo;
use axum::http::{HeaderName, HeaderValue};
use tower_http::{compression::CompressionLayer, services::{ServeDir, ServeFile}, set_header::SetResponseHeaderLayer};

#[derive(Clone)]
struct AppState {
    news: Arc<news::News>,
    data_dir: Arc<String>,
    store: Arc<Store>,
    market: Arc<Market>,
    http: reqwest::Client,
    code: Arc<String>,
    /// tentatives de code ratées par adresse IP (anti force brute)
    fails: Arc<Mutex<HashMap<IpAddr, Fails>>>,
}

/// Code refusé s'il est vide ou laissé à la valeur d'exemple (publique dans le dépôt).
fn weak_code(c: &str) -> bool {
    c.is_empty() || c.eq_ignore_ascii_case("change-moi") || c.eq_ignore_ascii_case("changeme")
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

    // Code d'accès : variable VIGIE_CODE si elle est assez solide, sinon code aléatoire mémorisé
    let (code, generated) = {
        let mut d = store.data.write().await;
        let env_code = std::env::var("VIGIE_CODE").unwrap_or_default().trim().to_string();
        if !weak_code(&env_code) {
            if env_code.chars().count() < 6 {
                println!("⚠ VIGIE_CODE est court : 8 caractères ou plus sont conseillés.");
            }
            (env_code, false)
        } else {
            if !env_code.is_empty() {
                println!("⚠ VIGIE_CODE est resté à la valeur d'exemple : un code aléatoire est utilisé à la place (voir ci-dessous).");
            }
            if weak_code(&d.access_code) {
                use rand::Rng;
                const CH: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
                let mut r = rand::thread_rng();
                d.access_code = (0..10).map(|_| CH[r.gen_range(0..CH.len())] as char).collect();
                store.save(&mut d);
            }
            (d.access_code.clone(), true)
        }
    };

    let news_store = Arc::new(news::News::open(&data_dir));
    news::spawn_loop(news_store.clone(), mock);
    let state = AppState {
        news: news_store,
        data_dir: Arc::new(data_dir.clone()),
        store: store.clone(),
        market: Arc::new(Market::new(mock)),
        http: reqwest::Client::builder().timeout(Duration::from_secs(15)).build().unwrap(),
        code: Arc::new(code.clone()),
        fails: Arc::new(Mutex::new(HashMap::new())),
    };

    tokio::spawn(alarm_loop(state.clone()));
    tokio::spawn(snapshot_loop(state.clone()));

    let api = Router::new()
        .route("/auth/check", get(auth_check))
        .route("/portfolio", get(get_portfolio).put(put_portfolio))
        .route("/portfolio/history", get(portfolio_history))
        .route("/platforms", get(get_platforms).put(put_platforms))
        .route("/calendar", get(calendar))
        .route("/news", get(get_news))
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
        // en-têtes de sécurité (pas de CORS : seul le site lui-même appelle l'API depuis un navigateur)
        // le navigateur doit toujours vérifier s'il existe une version plus récente des fichiers
        .layer(SetResponseHeaderLayer::if_not_present(HeaderName::from_static("cache-control"), HeaderValue::from_static("no-cache")))
        .layer(SetResponseHeaderLayer::overriding(HeaderName::from_static("x-frame-options"), HeaderValue::from_static("DENY")))
        .layer(SetResponseHeaderLayer::overriding(HeaderName::from_static("x-content-type-options"), HeaderValue::from_static("nosniff")))
        .layer(SetResponseHeaderLayer::overriding(HeaderName::from_static("referrer-policy"), HeaderValue::from_static("no-referrer")))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
                 connect-src 'self' https://api.github.com; frame-ancestors 'none'; base-uri 'none'; object-src 'none'; form-action 'self'",
            ),
        ))
        .with_state(state);

    println!("==============================================");
    println!(" NidPie (version {}) démarré sur le port {port}{}", version(), if mock { "  (MODE SIMULÉ)" } else { "" });
    if generated {
        println!(" Code d'accès généré : {code}  (définissez VIGIE_CODE pour choisir le vôtre)");
    } else {
        println!(" Code d'accès : celui de VIGIE_CODE");
    }
    println!("==============================================");
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await.expect("port occupé");
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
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
const MAX_FAILS: u32 = 10;
const LOCK_BASE: Duration = Duration::from_secs(15 * 60);
const LOCK_MAX: Duration = Duration::from_secs(24 * 3600);

/// Essais ratés d'une adresse IP. Chaque nouveau blocage dure deux fois plus longtemps (15 min, 30 min… 24 h).
pub struct Fails {
    count: u32,
    last: Instant,
    strikes: u32,
}
fn lock_time(strikes: u32) -> Duration {
    LOCK_BASE.saturating_mul(1u32 << strikes.min(7)).min(LOCK_MAX)
}

/// Comparaison en temps constant (ne révèle pas, par sa durée, combien de caractères sont justes).
fn same(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        diff |= (*a.get(i).unwrap_or(&0) ^ *b.get(i).unwrap_or(&0)) as usize;
    }
    diff == 0
}

/// Nom d'hôte accepté : adresse IP, nom local (sans point, .local, .lan, .ts.net…) ou nom listé dans VIGIE_HOSTS.
/// Bloque le « DNS rebinding » : un site piégé qui se fait passer pour le serveur arrive avec son propre nom de domaine.
fn host_ok(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    let h = if h.starts_with('[') {
        h.split(']').next().unwrap_or("").trim_start_matches('[').to_string()
    } else if h.matches(':').count() == 1 {
        h.split(':').next().unwrap_or("").to_string()
    } else {
        h
    };
    if h.is_empty() || h.parse::<IpAddr>().is_ok() || !h.contains('.') {
        return true;
    }
    if [".local", ".lan", ".home", ".internal", ".localhost", ".home.arpa", ".ts.net"].iter().any(|s| h.ends_with(s)) {
        return true;
    }
    std::env::var("VIGIE_HOSTS").unwrap_or_default().split(',').any(|x| x.trim().eq_ignore_ascii_case(&h))
}

async fn auth(State(st): State<AppState>, ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap, req: Request, next: Next) -> Response {
    let host = headers.get("host").and_then(|v| v.to_str().ok()).unwrap_or("");
    if !host_ok(host) {
        return (StatusCode::MISDIRECTED_REQUEST, Json(json!({ "error": "nom d'hôte non autorisé (ajoutez-le à VIGIE_HOSTS)" }))).into_response();
    }
    let given = headers.get("x-vigie-code").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string();
    // Sans code du tout : simple refus, sans compter d'essai. Sinon n'importe quelle page web
    // (qui ne peut pas envoyer cet en-tête) pourrait faire bloquer l'utilisateur.
    if given.is_empty() {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "code d'accès requis" }))).into_response();
    }
    let ip = addr.ip();
    {
        let mut f = st.fails.lock().unwrap();
        f.retain(|_, x| x.last.elapsed() < LOCK_MAX);
        if let Some(x) = f.get_mut(&ip) {
            if x.count >= MAX_FAILS {
                if x.last.elapsed() < lock_time(x.strikes) {
                    return (StatusCode::TOO_MANY_REQUESTS, Json(json!({ "error": "trop d'essais : réessayez plus tard" }))).into_response();
                }
                x.strikes += 1; // blocage terminé : le prochain durera deux fois plus longtemps
                x.count = 0;
            }
        }
    }
    if same(given.as_bytes(), st.code.as_bytes()) {
        st.fails.lock().unwrap().remove(&ip);
        return next.run(req).await;
    }
    {
        let mut f = st.fails.lock().unwrap();
        let x = f.entry(ip).or_insert(Fails { count: 0, last: Instant::now(), strikes: 0 });
        x.count += 1;
        x.last = Instant::now();
        if x.count == MAX_FAILS {
            println!("[sécurité] {ip} bloquée {} min après {MAX_FAILS} codes faux", lock_time(x.strikes).as_secs() / 60);
        }
    }
    tokio::time::sleep(Duration::from_millis(400)).await; // ralentit les essais en série
    (StatusCode::UNAUTHORIZED, Json(json!({ "error": "code d'accès invalide" }))).into_response()
}

// -------------------------------------------------------------------- marché
#[derive(Deserialize)]
struct SearchQ {
    q: String,
}
async fn search(State(st): State<AppState>, Query(q): Query<SearchQ>) -> Json<Value> {
    let q: String = q.q.chars().take(64).collect();
    Json(json!(st.market.search(&q).await))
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
    d.positions = list
        .into_iter()
        .filter(|p| p.qty.is_finite())
        .take(200)
        .map(|mut p| {
            p.note = p.note.chars().take(500).collect();
            p.platform = p.platform.trim().chars().take(40).collect();
            p.name = p.name.chars().take(120).collect();
            p.ops = std::mem::take(&mut p.ops)
                .into_iter()
                .filter(|o| o.qty.is_finite() && o.qty > 0.0 && matches!(o.kind.as_str(), "buy" | "sell" | "start"))
                .filter(|o| o.price.is_none_or(|x| x.is_finite() && x >= 0.0) && o.fee.is_none_or(|x| x.is_finite() && x >= 0.0))
                .take(2000)
                .map(|mut o| {
                    o.id = o.id.chars().take(40).collect();
                    o.date = o.date.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect();
                    o.platform = o.platform.trim().chars().take(40).collect();
                    o.note = o.note.chars().take(300).collect();
                    o
                })
                .collect();
            // ordre chronologique (le solde de départ, sans date, en premier)
            p.ops.sort_by(|a, b| a.date.cmp(&b.date));
            p.apply_ops();
            p
        })
        .collect();
    st.store.save(&mut d);
    Json(json!(d.positions))
}
async fn get_platforms(State(st): State<AppState>) -> Json<Value> {
    Json(json!(st.store.data.read().await.platforms))
}
async fn put_platforms(State(st): State<AppState>, Json(map): Json<HashMap<String, PlatformInfo>>) -> Json<Value> {
    let mut d = st.store.data.write().await;
    d.platforms = map
        .into_iter()
        .map(|(k, mut v)| {
            v.memo = v.memo.chars().take(5000).collect();
            v.every_days = v.every_days.min(366);
            v.last_check = v.last_check.chars().filter(|c| c.is_ascii_digit() || *c == '-').take(10).collect();
            (k.trim().chars().take(40).collect::<String>(), v)
        })
        .filter(|(k, _)| !k.is_empty())
        .take(60)
        .collect();
    st.store.save(&mut d);
    Json(json!(d.platforms))
}
async fn portfolio_history(State(st): State<AppState>) -> Json<Value> {
    Json(json!(st.store.data.read().await.portfolio_history))
}

/// Une fois par heure : valeur du portefeuille en euros, enregistrée pour la journée en cours.
async fn snapshot_loop(st: AppState) {
    tokio::time::sleep(Duration::from_secs(60)).await;
    let mut tick = tokio::time::interval(Duration::from_secs(3600));
    loop {
        tick.tick().await;
        let positions = st.store.data.read().await.positions.clone();
        if positions.is_empty() {
            continue;
        }
        let mut syms: Vec<String> = positions.iter().map(|p| p.symbol.clone()).collect();
        syms.push("EURUSD=X".into());
        syms.sort();
        syms.dedup();
        let q = st.market.quotes(&syms).await;
        let fx = q.get("EURUSD=X").map(|x| x.price).filter(|x| *x > 0.0);
        let to_eur = |v: f64, cur: &str| match cur {
            "EUR" => Some(v),
            "USD" => fx.map(|f| v / f),
            _ => None,
        };
        let (mut value, mut cost, mut cost_ok) = (0.0, 0.0, true);
        let mut missing = false;
        for p in &positions {
            let Some(x) = q.get(&p.symbol) else { missing = true; continue };
            match to_eur(p.qty * x.price, &x.currency) {
                Some(v) => value += v,
                None => missing = true,
            }
            match p.cost.and_then(|c| to_eur(c * p.qty, &x.currency)) {
                Some(c) => cost += c,
                None => cost_ok = false,
            }
        }
        if missing || value <= 0.0 {
            continue; // cours incomplets : on ne fausse pas l'historique
        }
        let date = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let snap = Snapshot { date: date.clone(), value: (value * 100.0).round() / 100.0, cost: cost_ok.then_some((cost * 100.0).round() / 100.0) };
        let mut d = st.store.data.write().await;
        match d.portfolio_history.last_mut() {
            Some(l) if l.date == date => *l = snap,
            _ => d.portfolio_history.push(snap),
        }
        let n = d.portfolio_history.len();
        if n > 3660 {
            d.portfolio_history.drain(0..n - 3660);
        }
        st.store.save(&mut d);
    }
}

#[derive(Deserialize)]
struct CalQ {
    symbols: String,
}
/// Agenda des actions (les cryptos et indices n'ont ni résultats ni dividendes).
async fn calendar(State(st): State<AppState>, Query(q): Query<CalQ>) -> Json<Value> {
    let syms: Vec<String> = q
        .symbols
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 24 && !s.starts_with("BINANCE:") && !s.starts_with('^') && !s.contains('=') && !s.ends_with("-USD") && !s.ends_with("-EUR"))
        .take(40)
        .collect();
    let futs = syms.iter().map(|s| st.market.calendar(s));
    Json(json!(futures_util::future::join_all(futs).await))
}

#[derive(Deserialize)]
struct NewsQ {
    #[serde(default)]
    days: Option<i64>,
    /// décalage horaire du navigateur en minutes (pour couper les journées à minuit local)
    #[serde(default)]
    tz: Option<i64>,
    /// "fr" ou "en" pour une seule langue ; absent = toutes
    #[serde(default)]
    lang: Option<String>,
}
async fn get_news(State(st): State<AppState>, Query(q): Query<NewsQ>) -> Json<Value> {
    let watch: Vec<(String, Vec<String>)> = st.store.data.read().await.watchlist.iter().map(|w| (w.symbol.clone(), news::keys_for(&w.symbol, &w.name))).collect();
    let days = q.days.unwrap_or(7).clamp(1, 14);
    let tz = q.tz.unwrap_or(60).clamp(-14 * 60, 14 * 60) * 60;
    let mut items = st.news.items.lock().unwrap().clone();
    if let Some(l) = q.lang.as_deref().filter(|l| *l == "fr" || *l == "en") {
        items.retain(|i| i.lang == l);
    }
    let digest = news::digest(&items, &watch, days, tz, 12);
    let status = st.news.status.lock().unwrap().clone();
    Json(json!({ "days": digest, "sources": status }))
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
    let ch: Vec<char> = t.token.chars().collect();
    let hint = if ch.len() > 10 { format!("{}…{}", ch[..6].iter().collect::<String>(), ch[ch.len() - 4..].iter().collect::<String>()) } else { String::new() };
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
        // format d'un jeton Telegram : chiffres, deux-points, lettres/chiffres/_/- (il est placé dans une adresse)
        if let Some(t) = p.token.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
            if t.len() <= 100 && t.contains(':') && t.chars().all(|c| c.is_ascii_alphanumeric() || ":_-".contains(c)) {
                d.telegram.token = t;
            }
        }
        if let Some(c) = p.chat_id.map(|c| c.trim().to_string()) {
            if c.len() <= 32 && c.chars().all(|c| c.is_ascii_alphanumeric() || "-_@".contains(c)) {
                d.telegram.chat_id = c;
            }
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
        .map_err(|e| err(StatusCode::BAD_GATEWAY, e.without_url().to_string()))?
        .json()
        .await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, e.without_url().to_string()))?;
    if v["ok"] != true {
        return Err(err(StatusCode::BAD_REQUEST, "jeton refusé par Telegram"));
    }
    let chat = v["result"]
        .as_array()
        .and_then(|r| r.iter().rev().find_map(|u| u["message"]["chat"].as_object().filter(|c| c.get("type").and_then(|t| t.as_str()) == Some("private")).cloned()))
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
    send_telegram(&st, if en { "✅ <b>NidPie</b> is connected. Your price alerts will arrive here." } else { "✅ <b>NidPie</b> est bien connecté. Vos alertes de prix arriveront ici." })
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
        .map_err(|e| e.without_url().to_string())?;
    if r.status().is_success() { Ok(()) } else { Err(format!("Telegram a répondu {}", r.status())) }
}

// -------------------------------------------------------------------- surveillance des alarmes
/// Échappe le texte inséré dans un message Telegram en HTML (ex. « Procter & Gamble »).
fn html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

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
            let note = a.note.as_deref().map(|n| format!("\n📝 {}", html(n))).unwrap_or_default();
            let name = html(&a.name);
            let msg = if a.kind == "pct" {
                let arrow = if chg >= 0.0 { "📈" } else { "📉" };
                if en {
                    format!("🔔 <b>{}</b> {arrow} moved <b>{:+.2}%</b> (threshold ±{}%)\nCurrent price: {} {c}{note}", name, chg, a.pct.unwrap_or(0.0), fmt_price(p))
                } else {
                    format!(
                        "🔔 <b>{}</b> {arrow} bouge de <b>{:+.2} %</b> (seuil ±{} %)\nPrix actuel : {} {c}{note}",
                        name, chg, a.pct.unwrap_or(0.0), fmt_price(p)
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
                format!("🔔 <b>{}</b> {verb} <b>{} {c}</b>\n{label} {} {c}{note}", name, fmt_price(a.price), fmt_price(p))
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
    #[test]
    fn achats_dca() {
        use crate::store::Op;
        let op = |kind: &str, qty: f64, price: Option<f64>, fee: Option<f64>| Op { id: String::new(), date: String::new(), kind: kind.into(), qty, price, fee, platform: String::new(), note: String::new() };
        let mut p = crate::store::Position { id: "x".into(), symbol: "BTC".into(), name: String::new(), qty: 0.0, cost: None, note: String::new(), platform: String::new(), ops: vec![] };
        p.ops = vec![op("buy", 1.0, Some(100.0), None), op("buy", 1.0, Some(200.0), Some(10.0))];
        p.apply_ops();
        assert_eq!(p.qty, 2.0);
        assert_eq!(p.cost, Some(155.0));
        p.ops.push(op("sell", 0.5, Some(300.0), None));
        p.apply_ops();
        assert_eq!(p.qty, 1.5);
        assert!((p.cost.unwrap() - 155.0).abs() < 1e-9, "une vente ne change pas le prix moyen");
        p.ops.push(op("buy", 0.5, None, None));
        p.apply_ops();
        assert_eq!(p.qty, 2.0);
        assert_eq!(p.cost, None, "un achat sans prix rend le prix moyen inconnu");
    }

    use super::{fmt_price, host_ok, html, lock_time, same, weak_code};
    #[test]
    fn hotes_et_blocage() {
        for h in ["192.168.1.50:8420", "zima", "zima.local:8420", "zima.tail1234.ts.net", "[fe80::1]:8420", "localhost:8420"] {
            assert!(host_ok(h), "{h}");
        }
        assert!(!host_ok("evil.example.com") && !host_ok("evil.example.com:8420") && !host_ok("192.168.1.50.evil.com"));
        assert_eq!(lock_time(0).as_secs(), 900);
        assert_eq!(lock_time(1).as_secs(), 1800);
        assert_eq!(lock_time(30).as_secs(), 86400);
    }
    #[test]
    fn securite() {
        assert!(same(b"abc123", b"abc123"));
        assert!(!same(b"abc123", b"abc124"));
        assert!(!same(b"abc", b"abc123"));
        assert!(!same(b"", b"x"));
        assert!(weak_code("change-moi") && weak_code("") && !weak_code("1234"));
        assert!(!weak_code("k7vq2mxd9p"));
        assert_eq!(html("Procter & Gamble <b>"), "Procter &amp; Gamble &lt;b&gt;");
    }
    #[test]
    fn prix() {
        assert_eq!(fmt_price(98450.7), "98 451");
        assert_eq!(fmt_price(512.345), "512,35");
        assert_eq!(fmt_price(1234567.0), "1 234 567");
    }
}
