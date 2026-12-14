//! NidPie — serveur personnel de suivi de marchés (cryptos, actions, indices).
//! Sert le site web, stocke liste de suivi / dessins / alarmes, surveille les prix
//! et envoie les alertes sur Telegram.
mod accounts;
mod clean;
mod market;
mod news;
mod store;
mod wallets;

use axum::{
    Json, Router,
    extract::{Extension, Path, Query, Request, State},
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
    /// données de chaque compte
    spaces: Arc<store::Spaces>,
    accounts: Arc<accounts::Accounts>,
    market: Arc<Market>,
    http: reqwest::Client,
    code: Arc<String>,
    /// tentatives de code ratées par adresse IP (anti force brute)
    fails: Arc<Mutex<HashMap<IpAddr, Fails>>>,
    /// inscriptions récentes par adresse IP (limite anti-abus)
    signups: Arc<Mutex<HashMap<IpAddr, Vec<Instant>>>>,
}

/// Compte de la requête en cours (déterminé par le jeton ou le code d'accès).
#[derive(Clone)]
struct Me {
    id: String,
    store: Arc<Store>,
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
        spaces: Arc::new(store::Spaces::new(&data_dir, store.clone())),
        accounts: Arc::new(accounts::Accounts::open(&data_dir)),
        market: Arc::new(Market::new(mock)),
        http: reqwest::Client::builder().timeout(Duration::from_secs(15)).build().unwrap(),
        code: Arc::new(code.clone()),
        fails: Arc::new(Mutex::new(HashMap::new())),
        signups: Arc::new(Mutex::new(HashMap::new())),
    };

    tokio::spawn(alarm_loop(state.clone()));
    tokio::spawn(snapshot_loop(state.clone()));
    tokio::spawn(backup_loop(state.clone()));
    tokio::spawn(wallet_loop(state.clone()));

    let api = Router::new()
        .route("/auth/check", get(auth_check))
        .route("/portfolio", get(get_portfolio).put(put_portfolio))
        .route("/portfolio/history", get(portfolio_history))
        .route("/platforms", get(get_platforms).put(put_platforms))
        .route("/virtuals", get(get_virtuals).put(put_virtuals))
        .route("/calendar", get(calendar))
        .route("/news", get(get_news))
        .route("/sentiment", get(get_sentiment))
        .route("/notes", get(get_note).put(put_note))
        .route("/search", get(search))
        .route("/candles", get(candles))
        .route("/quotes", get(quotes))
        .route("/movers", get(get_movers))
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
        .route("/account", get(account_me).delete(account_delete))
        .route("/account/password", post(account_password))
        .route("/account/logout", post(account_logout))
        .route("/account/logout-all", post(account_logout_all))
        .route("/account/settings", axum::routing::put(account_settings))
        .route("/account/avatar", get(avatar_get).put(avatar_put).delete(avatar_delete))
        .route("/wallets/check", post(wallet_check))
        .route("/wallets/refresh", post(wallet_refresh))
        .route("/wallets/assets", get(wallet_assets))
        .route("/wallets/explore", post(wallet_explore))
        .route("/wallets/taostats", get(taostats_get).put(taostats_put))
        .route("/admin/users", get(admin_users))
        .route("/admin/users/{id}", axum::routing::delete(admin_delete_user))
        .route("/backup", get(backup_download))
        .route("/restore", post(backup_restore))
        .route("/backups", get(backups_list))
        .route("/usage", get(usage))
        .route("/backups/{name}/restore", post(backups_restore))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth))
        .route("/account/config", get(account_config))
        .route("/account/login", post(account_login))
        .route("/account/register", post(account_register))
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

async fn auth_check(State(st): State<AppState>, Extension(me): Extension<Me>) -> Json<Value> {
    let lang = me.store.data.read().await.telegram.lang.clone();
    let username = st.accounts.data.read().await.users.iter().find(|u| u.id == me.id).map(|u| u.username.clone()).unwrap_or_default();
    Json(json!({ "ok": true, "version": version(), "build_date": build_date(), "lang": if lang.is_empty() { "fr".to_string() } else { lang }, "user": username, "owner": me.id == accounts::OWNER }))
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
    // code d'accès du serveur : ouvre le compte du propriétaire ; sinon jeton de session d'un compte
    let user = if same(given.as_bytes(), st.code.as_bytes()) {
        Some(accounts::OWNER.to_string())
    } else if given.len() == 64 && given.chars().all(|c| c.is_ascii_hexdigit()) {
        st.accounts.session_user(&given).await
    } else {
        None
    };
    if let Some(id) = user {
        st.fails.lock().unwrap().remove(&ip);
        let store = st.spaces.get(&id).await;
        let mut req = req;
        req.extensions_mut().insert(Me { id, store });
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

// -------------------------------------------------------------------- comptes
async fn user_ids(st: &AppState) -> Vec<String> {
    st.accounts.data.read().await.users.iter().map(|u| u.id.clone()).collect()
}

/// Vrai si l'adresse IP est bloquée après trop d'essais ratés (connexion ou code).
fn locked(st: &AppState, ip: IpAddr) -> bool {
    let mut f = st.fails.lock().unwrap();
    f.retain(|_, x| x.last.elapsed() < LOCK_MAX);
    if let Some(x) = f.get_mut(&ip) {
        if x.count >= MAX_FAILS {
            if x.last.elapsed() < lock_time(x.strikes) {
                return true;
            }
            x.strikes += 1;
            x.count = 0;
        }
    }
    false
}
fn add_fail(st: &AppState, ip: IpAddr) {
    let mut f = st.fails.lock().unwrap();
    let x = f.entry(ip).or_insert(Fails { count: 0, last: Instant::now(), strikes: 0 });
    x.count += 1;
    x.last = Instant::now();
    if x.count == MAX_FAILS {
        println!("[sécurité] {ip} bloquée {} min après {MAX_FAILS} essais ratés", lock_time(x.strikes).as_secs() / 60);
    }
}

fn host_guard(headers: &HeaderMap) -> Result<(), (StatusCode, Json<Value>)> {
    let host = headers.get("host").and_then(|v| v.to_str().ok()).unwrap_or("");
    if host_ok(host) { Ok(()) } else { Err(err(StatusCode::MISDIRECTED_REQUEST, "nom d'hôte non autorisé (ajoutez-le à VIGIE_HOSTS)")) }
}

/// Public : faut-il proposer l'inscription ?
async fn account_config(State(st): State<AppState>, headers: HeaderMap) -> ApiResult {
    host_guard(&headers)?;
    let d = st.accounts.data.read().await;
    Ok(Json(json!({ "open_signup": d.open_signup && d.users.len() < accounts::MAX_USERS })))
}

#[derive(Deserialize)]
struct Creds {
    username: String,
    password: String,
    #[serde(default)]
    device: String,
}

async fn account_login(State(st): State<AppState>, ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(c): Json<Creds>) -> ApiResult {
    host_guard(&headers)?;
    let ip = addr.ip();
    if locked(&st, ip) {
        return Err(err(StatusCode::TOO_MANY_REQUESTS, "trop d'essais : réessayez plus tard"));
    }
    let name = c.username.trim().to_lowercase();
    let found = st.accounts.data.read().await.users.iter().find(|u| !u.username.is_empty() && u.username.to_lowercase() == name).map(|u| (u.id.clone(), u.pass.clone()));
    let pass = c.password.clone();
    let stored = found.as_ref().map(|f| f.1.clone()).filter(|p| !p.is_empty()).unwrap_or_else(|| accounts::dummy_hash().to_string());
    let ok = accounts::check_async(pass, stored).await;
    match found {
        Some((id, p)) if ok && !p.is_empty() => {
            st.fails.lock().unwrap().remove(&ip);
            let token = st.accounts.new_session(&id, &c.device).await;
            Ok(Json(json!({ "token": token, "user": c.username.trim(), "owner": id == accounts::OWNER })))
        }
        _ => {
            add_fail(&st, ip);
            tokio::time::sleep(Duration::from_millis(400)).await;
            Err(err(StatusCode::UNAUTHORIZED, "identifiant ou mot de passe incorrect"))
        }
    }
}

async fn account_register(State(st): State<AppState>, ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(c): Json<Creds>) -> ApiResult {
    host_guard(&headers)?;
    let ip = addr.ip();
    if locked(&st, ip) {
        return Err(err(StatusCode::TOO_MANY_REQUESTS, "trop d'essais : réessayez plus tard"));
    }
    let name = c.username.trim().to_string();
    if !crate::accounts::valid_username(&name) {
        return Err(err(StatusCode::BAD_REQUEST, "identifiant : 3 à 32 caractères (lettres, chiffres, . _ -)"));
    }
    if !crate::accounts::valid_password(&c.password) {
        return Err(err(StatusCode::BAD_REQUEST, "mot de passe : au moins 8 caractères"));
    }
    {
        let d = st.accounts.data.read().await;
        if !d.open_signup {
            return Err(err(StatusCode::FORBIDDEN, "les inscriptions sont fermées sur ce serveur"));
        }
        if d.users.len() >= accounts::MAX_USERS {
            return Err(err(StatusCode::FORBIDDEN, "nombre maximal de comptes atteint"));
        }
    }
    // au plus 5 inscriptions par heure et par adresse IP
    {
        let mut m = st.signups.lock().unwrap();
        let v = m.entry(ip).or_default();
        v.retain(|t| t.elapsed() < Duration::from_secs(3600));
        if v.len() >= 5 {
            return Err(err(StatusCode::TOO_MANY_REQUESTS, "trop d'inscriptions depuis cette adresse : réessayez plus tard"));
        }
        v.push(Instant::now());
    }
    let pass = c.password.clone();
    let hash = accounts::hash_async(pass).await;
    if hash.is_empty() {
        return Err(err(StatusCode::INTERNAL_SERVER_ERROR, "erreur interne"));
    }
    let id = {
        let mut d = st.accounts.data.write().await;
        if d.users.iter().any(|u| u.username.eq_ignore_ascii_case(&name)) {
            return Err(err(StatusCode::CONFLICT, "cet identifiant est déjà pris"));
        }
        let id: String = format!("u{}", &crate::accounts::random_token()[..16]);
        d.users.push(accounts::Account { id: id.clone(), username: name.clone(), pass: hash, created: now() });
        st.accounts.write(&d);
        id
    };
    println!("[compte] nouveau compte « {name} »");
    let token = st.accounts.new_session(&id, &c.device).await;
    Ok(Json(json!({ "token": token, "user": name, "owner": false })))
}

async fn account_me(State(st): State<AppState>, Extension(me): Extension<Me>) -> Json<Value> {
    let d = st.accounts.data.read().await;
    let u = d.users.iter().find(|u| u.id == me.id);
    let owner = me.id == accounts::OWNER;
    Json(json!({
        "user": u.map(|u| u.username.clone()).unwrap_or_default(),
        "has_password": u.is_some_and(|u| !u.pass.is_empty()),
        "owner": owner,
        "created": u.map(|u| u.created),
        "sessions": d.sessions.iter().filter(|s| s.user == me.id).count(),
        "open_signup": d.open_signup,
        "users": if owner { Some(d.users.len()) } else { None },
    }))
}

#[derive(Deserialize)]
struct PassChange {
    #[serde(default)]
    current: String,
    #[serde(default)]
    username: Option<String>,
    new: String,
}
/// Change le mot de passe (et, pour le propriétaire, choisit son identifiant la première fois).
async fn account_password(State(st): State<AppState>, ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap, Extension(me): Extension<Me>, Json(p): Json<PassChange>) -> ApiResult {
    let ip = addr.ip();
    if locked(&st, ip) {
        return Err(err(StatusCode::TOO_MANY_REQUESTS, "trop d'essais : réessayez plus tard"));
    }
    if !crate::accounts::valid_password(&p.new) {
        return Err(err(StatusCode::BAD_REQUEST, "mot de passe : au moins 8 caractères"));
    }
    let (stored, cur_name) = {
        let d = st.accounts.data.read().await;
        let u = d.users.iter().find(|u| u.id == me.id).ok_or_else(|| err(StatusCode::NOT_FOUND, "compte introuvable"))?;
        (u.pass.clone(), u.username.clone())
    };
    // mot de passe actuel exigé s'il en existe un
    if !stored.is_empty() {
        let cur = p.current.clone();
        let ok = accounts::check_async(cur, stored).await;
        if !ok {
            add_fail(&st, ip);
            return Err(err(StatusCode::UNAUTHORIZED, "mot de passe actuel incorrect"));
        }
    }
    let new_name = match p.username.map(|u| u.trim().to_string()).filter(|u| !u.is_empty()) {
        Some(n) if cur_name.is_empty() => {
            if !crate::accounts::valid_username(&n) {
                return Err(err(StatusCode::BAD_REQUEST, "identifiant : 3 à 32 caractères (lettres, chiffres, . _ -)"));
            }
            Some(n)
        }
        _ => None,
    };
    if cur_name.is_empty() && new_name.is_none() {
        return Err(err(StatusCode::BAD_REQUEST, "choisissez un identifiant"));
    }
    let np = p.new.clone();
    let hash = accounts::hash_async(np).await;
    let mut d = st.accounts.data.write().await;
    if let Some(n) = &new_name {
        if d.users.iter().any(|u| u.id != me.id && u.username.eq_ignore_ascii_case(n)) {
            return Err(err(StatusCode::CONFLICT, "cet identifiant est déjà pris"));
        }
    }
    if let Some(u) = d.users.iter_mut().find(|u| u.id == me.id) {
        u.pass = hash;
        if let Some(n) = new_name {
            u.username = n;
        }
    }
    // nouveau mot de passe : les autres appareils connectés à ce compte sont déconnectés
    let keep = crate::accounts::token_hash(&bearer(&headers));
    d.sessions.retain(|x| x.user != me.id || x.hash == keep);
    st.accounts.write(&d);
    Ok(Json(json!({ "ok": true })))
}

fn bearer(headers: &HeaderMap) -> String {
    headers.get("x-vigie-code").and_then(|v| v.to_str().ok()).unwrap_or("").trim().to_string()
}

async fn account_logout(State(st): State<AppState>, headers: HeaderMap) -> Json<Value> {
    let h = crate::accounts::token_hash(&bearer(&headers));
    let mut d = st.accounts.data.write().await;
    d.sessions.retain(|s| s.hash != h);
    st.accounts.write(&d);
    Json(json!({ "ok": true }))
}

/// Déconnecte tous les appareils du compte (sauf le code d'accès du propriétaire, qui reste valable).
async fn account_logout_all(State(st): State<AppState>, Extension(me): Extension<Me>) -> Json<Value> {
    let mut d = st.accounts.data.write().await;
    d.sessions.retain(|s| s.user != me.id);
    st.accounts.write(&d);
    Json(json!({ "ok": true }))
}

#[derive(Deserialize)]
struct AccDel {
    password: String,
}
/// Supprime son propre compte et toutes ses données (pas possible pour le propriétaire).
async fn account_delete(State(st): State<AppState>, ConnectInfo(addr): ConnectInfo<SocketAddr>, Extension(me): Extension<Me>, Json(p): Json<AccDel>) -> ApiResult {
    if me.id == accounts::OWNER {
        return Err(err(StatusCode::FORBIDDEN, "le compte du propriétaire ne peut pas être supprimé"));
    }
    let ip = addr.ip();
    if locked(&st, ip) {
        return Err(err(StatusCode::TOO_MANY_REQUESTS, "trop d'essais : réessayez plus tard"));
    }
    let stored = st.accounts.data.read().await.users.iter().find(|u| u.id == me.id).map(|u| u.pass.clone()).unwrap_or_default();
    let pw = p.password.clone();
    if !accounts::check_async(pw, stored).await {
        add_fail(&st, ip);
        return Err(err(StatusCode::UNAUTHORIZED, "mot de passe incorrect"));
    }
    {
        let mut d = st.accounts.data.write().await;
        d.users.retain(|u| u.id != me.id);
        d.sessions.retain(|s| s.user != me.id);
        st.accounts.write(&d);
    }
    st.spaces.remove(&me.id).await;
    let _ = std::fs::remove_file(avatar_path(&st, &me.id));
    println!("[compte] compte supprimé ({})", me.id);
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct AccSettings {
    open_signup: bool,
}
async fn account_settings(State(st): State<AppState>, Extension(me): Extension<Me>, Json(p): Json<AccSettings>) -> ApiResult {
    if me.id != accounts::OWNER {
        return Err(err(StatusCode::FORBIDDEN, "réservé au propriétaire du serveur"));
    }
    let mut d = st.accounts.data.write().await;
    d.open_signup = p.open_signup;
    st.accounts.write(&d);
    Ok(Json(json!({ "open_signup": d.open_signup })))
}

// -------------------------------------------------------------------- adresses suivies (Ledger, lecture seule)
async fn wallet_assets() -> Json<Value> {
    Json(json!(wallets::ASSETS.iter().map(|a| json!({ "chain": a.0, "asset": a.1, "label": a.4, "ticker": wallets::ticker(a.0, a.1) })).collect::<Vec<_>>()))
}

#[derive(Deserialize)]
struct WalletQ {
    chain: String,
    address: String,
    #[serde(default)]
    asset: String,
}
/// Teste une adresse avant de l'ajouter : renvoie le solde lu.
async fn wallet_check(State(st): State<AppState>, Extension(me): Extension<Me>, Json(q): Json<WalletQ>) -> ApiResult {
    let key = me.store.data.read().await.taostats_key.clone();
    let asset = if q.asset.is_empty() { "native".to_string() } else { q.asset };
    wallets::balance(&st.http, &q.chain, &q.address, &asset, &key).await.map(|b| Json(json!({ "balance": b }))).map_err(|e| err(StatusCode::BAD_REQUEST, e))
}

#[derive(Deserialize)]
struct ExploreQ {
    address: String,
}
/// Tout ce qu'on lit sur une adresse ; une adresse 0x est lue sur Ethereum et sur BNB Smart Chain.
async fn wallet_explore(State(st): State<AppState>, Extension(me): Extension<Me>, Json(q): Json<ExploreQ>) -> ApiResult {
    let key = me.store.data.read().await.taostats_key.clone();
    let a = q.address.trim();
    let chains = wallets::detect(a);
    if chains.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "adresse non reconnue"));
    }
    let res = futures_util::future::join_all(chains.iter().map(|c| wallets::explore(&st.http, c, a, &key))).await;
    let mut items = Vec::new();
    let mut errors = Vec::new();
    for (c, r) in chains.iter().zip(res) {
        match r {
            Ok(v) => items.extend(v),
            Err(e) => errors.push(json!({ "chain": c, "error": e })),
        }
    }
    if items.is_empty() {
        let first = errors.first().and_then(|e| e["error"].as_str()).unwrap_or("lecture impossible").to_string();
        return Err(err(StatusCode::BAD_GATEWAY, first));
    }
    Ok(Json(json!({ "address": a, "chains": chains, "items": items, "errors": errors })))
}

async fn wallet_refresh(State(st): State<AppState>, Extension(me): Extension<Me>) -> Json<Value> {
    let changed = wallets_for(&st, &me.store).await;
    Json(json!({ "ok": true, "changed": changed }))
}

async fn taostats_get(Extension(me): Extension<Me>) -> Json<Value> {
    let k = me.store.data.read().await.taostats_key.clone();
    let hint = if k.chars().count() > 8 { format!("{}…{}", k.chars().take(4).collect::<String>(), k.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<String>()) } else { String::new() };
    Json(json!({ "configured": !k.is_empty(), "hint": hint }))
}
#[derive(Deserialize)]
struct KeyPut {
    key: String,
}
async fn taostats_put(Extension(me): Extension<Me>, Json(p): Json<KeyPut>) -> ApiResult {
    let k = p.key.trim().to_string();
    if !clean::taostats_key_ok(&k) {
        return Err(err(StatusCode::BAD_REQUEST, "clé invalide"));
    }
    let mut d = me.store.data.write().await;
    d.taostats_key = k;
    me.store.save(&mut d);
    drop(d);
    Ok(taostats_get(Extension(me)).await)
}

/// Toutes les 15 minutes : solde de chaque adresse suivie, mise à jour des quantités, mouvement noté
/// dans l'historique d'achats et signalé sur Telegram.
async fn wallet_loop(st: AppState) {
    tokio::time::sleep(Duration::from_secs(45)).await;
    let mut tick = tokio::time::interval(Duration::from_secs(15 * 60));
    loop {
        tick.tick().await;
        for id in user_ids(&st).await {
            let store = st.spaces.get(&id).await;
            wallets_for(&st, &store).await;
        }
    }
}

/// Relit les adresses suivies d'un compte. Renvoie le nombre de positions modifiées.
async fn wallets_for(st: &AppState, store: &Store) -> usize {
    let (todo, key) = {
        let d = store.data.read().await;
        let t: Vec<(String, Vec<store::Wallet>)> = d.positions.iter().filter(|p| !p.wallets.is_empty()).map(|p| (p.id.clone(), p.wallets.clone())).collect();
        (t, d.taostats_key.clone())
    };
    if todo.is_empty() {
        return 0;
    }
    let mut changed = 0;
    let mut alerts: Vec<String> = vec![];
    for (pid, ws) in todo {
        // lecture de toutes les adresses de la position
        let mut read: Vec<(String, Result<f64, String>)> = vec![];
        for w in &ws {
            read.push((w.id.clone(), wallets::balance(&st.http, &w.chain, &w.address, &w.asset, &key).await));
        }
        let symbol = store.data.read().await.positions.iter().find(|p| p.id == pid).map(|p| p.symbol.clone()).unwrap_or_default();
        let price = st.market.quotes(&[symbol.clone()]).await.get(&symbol).map(|q| q.price);
        let mut d = store.data.write().await;
        let Some(p) = d.positions.iter_mut().find(|p| p.id == pid) else { continue };
        let prev: Option<f64> = if p.wallets.iter().all(|w| w.last.is_some()) { Some(p.wallets.iter().map(|w| w.last.unwrap_or(0.0)).sum()) } else { None };
        let all_ok = read.iter().all(|r| r.1.is_ok());
        for (wid, r) in &read {
            if let Some(w) = p.wallets.iter_mut().find(|w| &w.id == wid) {
                w.checked = now();
                match r {
                    Ok(b) => {
                        w.last = Some(*b);
                        w.error.clear();
                    }
                    Err(e) => w.error = e.chars().take(160).collect(),
                }
            }
        }
        if !all_ok {
            store.save(&mut d); // erreur de lecture : on garde les quantités telles quelles
            continue;
        }
        let sum: f64 = p.wallets.iter().map(|w| w.last.unwrap_or(0.0)).sum();
        let sum = (sum * 1e10).round() / 1e10;
        // écart avec ce que la position contient déjà
        let base = match prev {
            Some(v) => v,
            None => p.qty, // premier relevé : on compare avec la quantité saisie jusque-là
        };
        let diff = ((sum - base) * 1e10).round() / 1e10;
        if diff.abs() > 0.0 {
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            if p.ops.is_empty() && p.qty > 0.0 {
                p.ops.push(store::Op { id: new_id(), date: String::new(), kind: "start".into(), qty: p.qty, price: p.cost, fee: None, platform: p.platform.clone(), note: String::new() });
            }
            if p.ops.is_empty() && p.qty == 0.0 && prev.is_none() {
                // nouvelle position sans historique : simple relevé du solde
                p.qty = sum;
            } else {
                p.ops.push(store::Op {
                    id: new_id(),
                    date: today,
                    kind: if diff > 0.0 { "buy".into() } else { "sell".into() },
                    qty: diff.abs(),
                    price,
                    fee: None,
                    platform: p.platform.clone(),
                    note: if prev.is_some() { "Mouvement détecté sur l'adresse suivie (prix du marché à ce moment, à corriger si besoin)".into() } else { "Ajustement au solde réel lu sur l'adresse (prix du marché, à corriger si besoin)".into() },
                });
                p.apply_ops();
                p.qty = sum; // la blockchain fait foi
            }
            if prev.is_some() {
                let s = html(&symbol.replace("BINANCE:", ""));
                let arrow = if diff > 0.0 { "📥 reçu" } else { "📤 envoyé" };
                alerts.push(format!("{arrow} <b>{} {s}</b>{}
Nouveau solde : {} {s}", fmt_qty(diff.abs()), if p.platform.is_empty() { String::new() } else { format!(" ({})", html(&p.platform)) }, fmt_qty(sum)));
            }
            changed += 1;
        }
        store.save(&mut d);
    }
    for a in alerts {
        let _ = send_telegram(st, store, &format!("🔔 <b>NidPie</b> · mouvement détecté
{a}")).await;
    }
    changed
}

fn fmt_qty(q: f64) -> String {
    let s = format!("{q:.8}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

// -------------------------------------------------------------------- gestion des comptes (propriétaire)
fn owner_only(me: &Me) -> Result<(), (StatusCode, Json<Value>)> {
    if me.id == crate::accounts::OWNER { Ok(()) } else { Err(err(StatusCode::FORBIDDEN, "réservé au propriétaire du serveur")) }
}

/// Liste des comptes : identifiant, création, dernière activité, appareils connectés. Jamais d'empreinte de mot de passe.
async fn admin_users(State(st): State<AppState>, Extension(me): Extension<Me>) -> ApiResult {
    owner_only(&me)?;
    let d = st.accounts.data.read().await;
    let list: Vec<Value> = d
        .users
        .iter()
        .map(|u| {
            let mine: Vec<&crate::accounts::Session> = d.sessions.iter().filter(|s| s.user == u.id).collect();
            json!({
                "id": u.id,
                "username": u.username,
                "owner": u.id == crate::accounts::OWNER,
                "created": u.created,
                "last_seen": mine.iter().map(|s| s.last).max(),
                "sessions": mine.len(),
                "has_avatar": avatar_path(&st, &u.id).exists(),
            })
        })
        .collect();
    Ok(Json(json!(list)))
}

/// Supprime un autre compte et toutes ses données (le compte du propriétaire ne peut pas l'être).
async fn admin_delete_user(State(st): State<AppState>, Extension(me): Extension<Me>, Path(id): Path<String>) -> ApiResult {
    owner_only(&me)?;
    if id == crate::accounts::OWNER {
        return Err(err(StatusCode::BAD_REQUEST, "le compte du propriétaire ne peut pas être supprimé"));
    }
    let name = {
        let mut d = st.accounts.data.write().await;
        let Some(u) = d.users.iter().find(|u| u.id == id).cloned() else {
            return Err(err(StatusCode::NOT_FOUND, "compte introuvable"));
        };
        d.users.retain(|x| x.id != id);
        d.sessions.retain(|s| s.user != id);
        st.accounts.write(&d);
        u.username
    };
    st.spaces.remove(&id).await;
    let _ = std::fs::remove_file(avatar_path(&st, &id));
    println!("[compte] « {name} » supprimé par le propriétaire");
    Ok(Json(json!({ "ok": true })))
}

// -------------------------------------------------------------------- photo de profil
/// Fichier de la photo : avatars/<identifiant interne nettoyé>.txt (image en « data URL »).
fn avatar_path(st: &AppState, id: &str) -> std::path::PathBuf {
    let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    std::path::Path::new(st.data_dir.as_str()).join("avatars").join(format!("{safe}.txt"))
}

async fn avatar_get(State(st): State<AppState>, Extension(me): Extension<Me>) -> Json<Value> {
    Json(json!({ "data": std::fs::read_to_string(avatar_path(&st, &me.id)).ok() }))
}

#[derive(Deserialize)]
struct AvatarPut {
    data: String,
}
/// Photo envoyée par le site, déjà recadrée et réduite (256 × 256). Seuls PNG, JPEG et WebP
/// de moins de 200 ko sont acceptés, et le contenu doit bien être une image de ce type.
async fn avatar_put(State(st): State<AppState>, Extension(me): Extension<Me>, Json(p): Json<AvatarPut>) -> ApiResult {
    use base64::Engine;
    let bad = || err(StatusCode::BAD_REQUEST, "image refusée (PNG, JPEG ou WebP de moins de 200 ko)");
    let (mime, b64) = p.data.strip_prefix("data:").and_then(|r| r.split_once(";base64,")).ok_or_else(bad)?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|_| bad())?;
    let ok = bytes.len() <= 200 * 1024
        && match mime {
            "image/png" => bytes.starts_with(&[0x89, b'P', b'N', b'G']),
            "image/jpeg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
            "image/webp" => bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
            _ => false,
        };
    if !ok {
        return Err(bad());
    }
    let f = avatar_path(&st, &me.id);
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    // on réécrit nous-mêmes la « data URL » à partir des octets vérifiés
    let clean = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes));
    std::fs::write(&f, clean).map_err(|_| err(StatusCode::INTERNAL_SERVER_ERROR, "enregistrement impossible"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600));
    }
    Ok(Json(json!({ "ok": true })))
}

async fn avatar_delete(State(st): State<AppState>, Extension(me): Extension<Me>) -> Json<Value> {
    let _ = std::fs::remove_file(avatar_path(&st, &me.id));
    Json(json!({ "ok": true }))
}

// -------------------------------------------------------------------- sauvegardes
/// Fichier de sauvegarde de toutes les données du compte (sans le code d'accès du serveur).
async fn backup_download(Extension(me): Extension<Me>) -> Response {
    let mut d = me.store.data.read().await.clone();
    d.access_code.clear();
    let name = format!("nidpie-sauvegarde-{}.json", chrono::Local::now().format("%Y-%m-%d"));
    let body = serde_json::to_string_pretty(&json!({ "app": "nidpie", "kind": "backup", "format": 1, "created": now(), "data": d })).unwrap_or_default();
    (
        [
            (axum::http::header::CONTENT_TYPE, "application/json; charset=utf-8".to_string()),
            (axum::http::header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
        ],
        body,
    )
        .into_response()
}

/// Remplace les données du compte par celles d'une sauvegarde. Une copie de l'état actuel est gardée
/// juste avant (« avant-restauration »), pour pouvoir revenir en arrière.
async fn restore_into(st: &AppState, me: &Me, v: Value) -> ApiResult {
    let inner = if v.get("kind").and_then(|k| k.as_str()) == Some("backup") { v.get("data").cloned().unwrap_or(Value::Null) } else { v };
    let mut data: store::Data = serde_json::from_value(inner).map_err(|_| err(StatusCode::BAD_REQUEST, "ce fichier n'est pas une sauvegarde NidPie valide"))?;
    let mut d = me.store.data.write().await;
    me.store.backup(&d, &st.spaces.backups_dir(&me.id), &format!("avant-restauration-{}", chrono::Local::now().format("%Y-%m-%d-%H%M%S")));
    data.access_code = d.access_code.clone(); // le code d'accès du serveur ne vient jamais d'un fichier
    data.revision = d.revision;
    // mêmes vérifications que pour chaque enregistrement : un fichier ne contourne rien
    let mut data = clean::data(data, &HashMap::new());
    data.access_code = d.access_code.clone();
    if !clean::fits(&data) {
        return Err(err(StatusCode::PAYLOAD_TOO_LARGE, "sauvegarde trop volumineuse"));
    }
    *d = data;
    me.store.save(&mut d);
    Ok(Json(json!({ "ok": true })))
}

async fn backup_restore(State(st): State<AppState>, Extension(me): Extension<Me>, Json(v): Json<Value>) -> ApiResult {
    restore_into(&st, &me, v).await
}

/// Place occupée par les données du compte, comparée à la limite.
async fn usage(Extension(me): Extension<Me>) -> Json<Value> {
    let d = me.store.data.read().await;
    let bytes = serde_json::to_vec(&*d).map(|b| b.len()).unwrap_or(0);
    let part = |v: serde_json::Result<Vec<u8>>| v.map(|b| b.len()).unwrap_or(0);
    Json(json!({
        "bytes": bytes,
        "max": clean::MAX_ACCOUNT_BYTES,
        "parts": {
            "positions": part(serde_json::to_vec(&d.positions)),
            "history": part(serde_json::to_vec(&d.portfolio_history)),
            "virtuals": part(serde_json::to_vec(&d.virtuals)),
            "notes": part(serde_json::to_vec(&d.notes)),
            "drawings": part(serde_json::to_vec(&d.drawings)),
            "alarms": part(serde_json::to_vec(&d.alarms)),
            "watchlist": part(serde_json::to_vec(&d.watchlist)),
        }
    }))
}

/// Sauvegardes automatiques gardées sur le serveur (les plus récentes d'abord).
async fn backups_list(State(st): State<AppState>, Extension(me): Extension<Me>) -> Json<Value> {
    let dir = st.spaces.backups_dir(&me.id);
    let mut list: Vec<Value> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let p = e.path();
                    let name = p.file_stem()?.to_str()?.to_string();
                    (p.extension()? == "json").then(|| json!({ "name": name, "size": e.metadata().map(|m| m.len()).unwrap_or(0) }))
                })
                .collect()
        })
        .unwrap_or_default();
    list.sort_by(|a, b| b["name"].as_str().cmp(&a["name"].as_str()));
    Json(json!(list))
}

async fn backups_restore(State(st): State<AppState>, Extension(me): Extension<Me>, Path(name): Path<String>) -> ApiResult {
    // nom de fichier strict : jamais de chemin
    if name.is_empty() || name.len() > 60 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(err(StatusCode::BAD_REQUEST, "sauvegarde inconnue"));
    }
    let f = st.spaces.backups_dir(&me.id).join(format!("{name}.json"));
    let txt = std::fs::read_to_string(&f).map_err(|_| err(StatusCode::NOT_FOUND, "sauvegarde introuvable"))?;
    let v: Value = serde_json::from_str(&txt).map_err(|_| err(StatusCode::BAD_REQUEST, "sauvegarde illisible"))?;
    restore_into(&st, &me, v).await
}

/// Une sauvegarde par jour et par compte, gardée 30 jours.
async fn backup_loop(st: AppState) {
    tokio::time::sleep(Duration::from_secs(120)).await;
    let mut tick = tokio::time::interval(Duration::from_secs(3 * 3600));
    loop {
        tick.tick().await;
        let day = chrono::Local::now().format("%Y-%m-%d").to_string();
        for id in user_ids(&st).await {
            let dir = st.spaces.backups_dir(&id);
            if dir.join(format!("{day}.json")).exists() {
                continue;
            }
            let store = st.spaces.get(&id).await;
            let d = store.data.read().await;
            store.backup(&d, &dir, &day);
        }
    }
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
/// Plus fortes hausses et baisses de tout le marché, gardées 5 minutes.
async fn get_movers(State(st): State<AppState>) -> Json<Value> {
    static CACHE: std::sync::Mutex<Option<(std::time::Instant, Value)>> = std::sync::Mutex::new(None);
    if let Some((at, v)) = CACHE.lock().unwrap().as_ref() {
        if at.elapsed() < std::time::Duration::from_secs(300) {
            return Json(v.clone());
        }
    }
    let v = st.market.movers().await;
    if !v["crypto"].is_null() || !v["stocks"].is_null() {
        *CACHE.lock().unwrap() = Some((std::time::Instant::now(), v.clone()));
    }
    Json(v)
}
async fn quotes(State(st): State<AppState>, Query(q): Query<QuotesQ>) -> Json<Value> {
    let syms: Vec<String> = q.symbols.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(60).collect();
    Json(json!(st.market.quotes(&syms).await))
}

// -------------------------------------------------------------------- liste de suivi
async fn get_watchlist(Extension(me): Extension<Me>) -> Json<Value> {
    Json(json!(me.store.data.read().await.watchlist))
}
async fn put_watchlist(Extension(me): Extension<Me>, Json(list): Json<Vec<WatchItem>>) -> Json<Value> {
    let mut d = me.store.data.write().await;
    d.watchlist = clean::watchlist(list);
    let ids: std::collections::HashSet<String> = d.groups.iter().map(|g| g.id.clone()).collect();
    for w in d.watchlist.iter_mut() {
        if !w.group.is_empty() && !ids.contains(&w.group) {
            w.group.clear();
        }
    }
    me.store.save(&mut d);
    Json(json!(d.watchlist))
}

async fn get_groups(Extension(me): Extension<Me>) -> Json<Value> {
    Json(json!(me.store.data.read().await.groups))
}
async fn put_groups(Extension(me): Extension<Me>, Json(list): Json<Vec<Group>>) -> Json<Value> {
    let mut d = me.store.data.write().await;
    d.groups = clean::groups(list);
    let ids: Vec<String> = d.groups.iter().map(|g| g.id.clone()).collect();
    for w in d.watchlist.iter_mut() {
        if !w.group.is_empty() && !ids.contains(&w.group) {
            w.group.clear();
        }
    }
    me.store.save(&mut d);
    Json(json!(d.groups))
}

// -------------------------------------------------------------------- logos (sans code : simples images)
async fn logo(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<SymQ>) -> Response {
    if host_guard(&headers).is_err() {
        return StatusCode::FORBIDDEN.into_response();
    }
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
async fn get_alarms(Extension(me): Extension<Me>) -> Json<Value> {
    let d = me.store.data.read().await;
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
async fn add_alarm(State(st): State<AppState>, Extension(me): Extension<Me>, Json(mut a): Json<NewAlarm>) -> ApiResult {
    a.symbol = clean::symbol(&a.symbol);
    a.name = clean::text(&a.name, 120);
    a.note = a.note.map(|n| clean::text(&n, 500));
    if a.symbol.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "symbole invalide"));
    }
    if me.store.data.read().await.alarms.len() >= clean::MAX_ALARMS {
        return Err(err(StatusCode::BAD_REQUEST, "500 alarmes au maximum"));
    }
    if a.kind.as_deref() == Some("pct") {
        let pct = a.pct.filter(|p| p.is_finite() && *p > 0.0 && *p <= 1000.0).ok_or_else(|| err(StatusCode::BAD_REQUEST, "pourcentage invalide"))?;
        let dir = match a.direction.as_deref() { Some("up") => "up", Some("down") => "down", _ => "both" };
        let name = if a.name.is_empty() { a.symbol.clone() } else { a.name };
        let alarm = Alarm {
            id: new_id(), symbol: a.symbol, name, price: 0.0, direction: dir.into(), kind: "pct".into(), pct: Some(pct),
            active: true, created_at: now(), triggered_at: None, triggered_price: None,
            note: a.note.filter(|n| !n.trim().is_empty()),
        };
        let mut d = me.store.data.write().await;
        d.alarms.push(alarm.clone());
        me.store.save(&mut d);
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
    let mut d = me.store.data.write().await;
    d.alarms.push(alarm.clone());
    me.store.save(&mut d);
    Ok(Json(json!(alarm)))
}

async fn delete_alarm(Extension(me): Extension<Me>, Path(id): Path<String>) -> Json<Value> {
    let mut d = me.store.data.write().await;
    d.alarms.retain(|a| a.id != id);
    me.store.save(&mut d);
    Json(json!({ "ok": true }))
}

async fn reactivate_alarm(State(st): State<AppState>, Extension(me): Extension<Me>, Path(id): Path<String>) -> ApiResult {
    let symbol = {
        let d = me.store.data.read().await;
        d.alarms.iter().find(|a| a.id == id).map(|a| a.symbol.clone())
    }
    .ok_or_else(|| err(StatusCode::NOT_FOUND, "alarme introuvable"))?;
    let current = st.market.quotes(std::slice::from_ref(&symbol)).await.get(&symbol).map(|q| q.price);
    let mut d = me.store.data.write().await;
    if let Some(a) = d.alarms.iter_mut().find(|a| a.id == id) {
        a.active = true;
        a.triggered_at = None;
        a.triggered_price = None;
        if let (Some(p), true) = (current, a.kind == "price") {
            a.direction = if a.price < p { "below".into() } else { "above".into() };
        }
    }
    me.store.save(&mut d);
    Ok(Json(json!({ "ok": true })))
}

async fn revision(Extension(me): Extension<Me>) -> Json<Value> {
    Json(json!({ "revision": me.store.data.read().await.revision }))
}

// -------------------------------------------------------------------- portefeuille & notes
async fn get_portfolio(Extension(me): Extension<Me>) -> Json<Value> {
    Json(json!(me.store.data.read().await.positions))
}
async fn put_portfolio(Extension(me): Extension<Me>, Json(list): Json<Vec<Position>>) -> Json<Value> {
    let mut d = me.store.data.write().await;
    let old: HashMap<String, store::Wallet> = d.positions.iter().flat_map(|p| p.wallets.iter().map(|w| (w.id.clone(), w.clone()))).collect();
    d.positions = clean::positions(list, &old);
    me.store.save(&mut d);
    Json(json!(d.positions))
}
async fn get_platforms(Extension(me): Extension<Me>) -> Json<Value> {
    Json(json!(me.store.data.read().await.platforms))
}
async fn put_platforms(Extension(me): Extension<Me>, Json(map): Json<HashMap<String, PlatformInfo>>) -> Json<Value> {
    let mut d = me.store.data.write().await;
    d.platforms = clean::platforms(map);
    me.store.save(&mut d);
    Json(json!(d.platforms))
}
async fn get_virtuals(Extension(me): Extension<Me>) -> Json<Value> {
    Json(json!(me.store.data.read().await.virtuals))
}
async fn put_virtuals(Extension(me): Extension<Me>, Json(list): Json<Vec<store::VirtualPf>>) -> Json<Value> {
    let mut d = me.store.data.write().await;
    d.virtuals = clean::virtuals(list);
    me.store.save(&mut d);
    Json(json!(d.virtuals))
}
async fn portfolio_history(Extension(me): Extension<Me>) -> Json<Value> {
    Json(json!(me.store.data.read().await.portfolio_history))
}

/// Une fois par heure : valeur du portefeuille en euros, enregistrée pour la journée en cours.
async fn snapshot_loop(st: AppState) {
    tokio::time::sleep(Duration::from_secs(60)).await;
    let mut tick = tokio::time::interval(Duration::from_secs(3600));
    loop {
        tick.tick().await;
        for id in user_ids(&st).await {
            let store = st.spaces.get(&id).await;
            snapshot_for(&st, &store).await;
        }
    }
}

async fn snapshot_for(st: &AppState, store: &Store) {
    let positions = store.data.read().await.positions.clone();
    if positions.is_empty() {
        return;
    }
    let mut syms: Vec<String> = positions.iter().map(|p| p.symbol.clone()).collect();
    syms.sort();
    syms.dedup();
    let mut q = st.market.quotes(&syms).await;
    // taux de change pour chaque devise rencontrée (comme le site) : EUR{X}=X, sinon cours Binance {X}EUR (paires cotées en BTC, ETH…)
    let curs: std::collections::BTreeSet<String> = q
        .values()
        .map(|x| if x.currency == "GBp" { "GBP".to_string() } else { x.currency.clone() })
        .filter(|c| c != "EUR" && (3..=5).contains(&c.len()) && c.chars().all(|ch| ch.is_ascii_uppercase()))
        .collect();
    let fx_syms: Vec<String> = curs.iter().flat_map(|c| [format!("EUR{c}=X"), format!("BINANCE:{c}EUR")]).collect();
    if !fx_syms.is_empty() {
        q.extend(st.market.quotes(&fx_syms).await);
    }
    let rate = |c: &str| -> Option<f64> {
        if let Some(r) = q.get(&format!("EUR{c}=X")).map(|x| x.price).filter(|x| x.is_finite() && *x > 0.0) {
            return Some(1.0 / r);
        }
        q.get(&format!("BINANCE:{c}EUR")).map(|x| x.price).filter(|x| x.is_finite() && *x > 0.0)
    };
    // montant dans la devise `cur` → euros (None si le taux est inconnu : on n'enregistre pas une valeur fausse)
    let to_eur = |v: f64, cur: &str| match cur {
        "EUR" => Some(v),
        "GBp" => rate("GBP").map(|r| v / 100.0 * r),
        c => rate(c).map(|r| v * r),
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
        return; // cours incomplets : on ne fausse pas l'historique
    }
    let date = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let snap = Snapshot { date: date.clone(), value: (value * 100.0).round() / 100.0, cost: cost_ok.then_some((cost * 100.0).round() / 100.0) };
    let mut d = store.data.write().await;
    match d.portfolio_history.last_mut() {
        Some(l) if l.date == date => *l = snap,
        _ => d.portfolio_history.push(snap),
    }
    let n = d.portfolio_history.len();
    if n > 3660 {
        d.portfolio_history.drain(0..n - 3660);
    }
    store.save(&mut d);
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
/// Indice crypto « peur et avidité » (alternative.me, gratuit, sans clé) : 31 derniers jours, gardé 30 minutes.
async fn get_sentiment(State(st): State<AppState>) -> ApiResult {
    static CACHE: std::sync::Mutex<Option<(std::time::Instant, Value)>> = std::sync::Mutex::new(None);
    if let Some((at, v)) = CACHE.lock().unwrap().as_ref() {
        if at.elapsed() < std::time::Duration::from_secs(1800) {
            return Ok(Json(v.clone()));
        }
    }
    let days: Vec<Value> = if std::env::var("VIGIE_MOCK").is_ok_and(|v| v == "1") {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 86400 * 86400;
        (0..31u64).map(|i| json!({ "t": now - i * 86400, "v": (25 + (i * 37 % 60)) as u64 - if i == 0 { 22 } else { 0 } })).collect()
    } else {
        let r = st.http.get("https://api.alternative.me/fng/?limit=31").send().await.map_err(|_| err(StatusCode::BAD_GATEWAY, "indice injoignable"))?;
        let v: Value = r.json().await.map_err(|_| err(StatusCode::BAD_GATEWAY, "indice illisible"))?;
        v["data"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|d| {
                        let num = |k: &str| d[k].as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| d[k].as_u64());
                        Some(json!({ "t": num("timestamp")?, "v": num("value")?.min(100) }))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    if days.is_empty() {
        return Err(err(StatusCode::BAD_GATEWAY, "indice indisponible"));
    }
    let out = json!({ "source": "alternative.me", "days": days });
    *CACHE.lock().unwrap() = Some((std::time::Instant::now(), out.clone()));
    Ok(Json(out))
}

async fn get_news(State(st): State<AppState>, Extension(me): Extension<Me>, Query(q): Query<NewsQ>) -> Json<Value> {
    let watch: Vec<(String, Vec<String>)> = me.store.data.read().await.watchlist.iter().map(|w| (w.symbol.clone(), news::keys_for(&w.symbol, &w.name))).collect();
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

async fn get_note(Extension(me): Extension<Me>, Query(q): Query<SymQ>) -> Json<Value> {
    let d = me.store.data.read().await;
    Json(json!({ "text": d.notes.get(&q.symbol).cloned().unwrap_or_default() }))
}
#[derive(Deserialize)]
struct NoteBody {
    text: String,
}
async fn put_note(Extension(me): Extension<Me>, Query(q): Query<SymQ>, Json(b): Json<NoteBody>) -> ApiResult {
    let sym = clean::symbol(&q.symbol);
    if sym.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "symbole invalide"));
    }
    let mut d = me.store.data.write().await;
    if b.text.trim().is_empty() {
        d.notes.remove(&sym);
    } else {
        if !d.notes.contains_key(&sym) && d.notes.len() >= clean::MAX_NOTES {
            return Err(err(StatusCode::BAD_REQUEST, "trop de notes"));
        }
        let prev = d.notes.insert(sym.clone(), b.text.chars().take(clean::MAX_NOTE_CHARS).collect());
        if !clean::fits(&d) {
            match prev { Some(p) => { d.notes.insert(sym, p); } None => { d.notes.remove(&sym); } }
            return Err(err(StatusCode::PAYLOAD_TOO_LARGE, "espace du compte plein"));
        }
    }
    me.store.save(&mut d);
    Ok(Json(json!({ "ok": true })))
}

// -------------------------------------------------------------------- dessins
#[derive(Deserialize)]
struct SymQ {
    symbol: String,
}
async fn get_drawings(Extension(me): Extension<Me>, Query(q): Query<SymQ>) -> Json<Value> {
    let d = me.store.data.read().await;
    Json(d.drawings.get(&q.symbol).cloned().unwrap_or(json!([])))
}
async fn put_drawings(Extension(me): Extension<Me>, Query(q): Query<SymQ>, Json(v): Json<Value>) -> ApiResult {
    let sym = clean::symbol(&q.symbol);
    if sym.is_empty() {
        return Err(err(StatusCode::BAD_REQUEST, "symbole invalide"));
    }
    let mut d = me.store.data.write().await;
    if v.as_array().map(|a| a.is_empty()).unwrap_or(true) {
        d.drawings.remove(&sym);
    } else {
        if !clean::drawing(&v) {
            return Err(err(StatusCode::PAYLOAD_TOO_LARGE, "dessins trop volumineux pour ce symbole"));
        }
        if !d.drawings.contains_key(&sym) && d.drawings.len() >= clean::MAX_DRAWINGS {
            return Err(err(StatusCode::BAD_REQUEST, "trop de symboles avec des dessins"));
        }
        let prev = d.drawings.insert(sym.clone(), v);
        if !clean::fits(&d) {
            match prev { Some(p) => { d.drawings.insert(sym, p); } None => { d.drawings.remove(&sym); } }
            return Err(err(StatusCode::PAYLOAD_TOO_LARGE, "espace du compte plein"));
        }
    }
    me.store.save(&mut d);
    Ok(Json(json!({ "ok": true })))
}

// -------------------------------------------------------------------- Telegram
async fn get_telegram(Extension(me): Extension<Me>) -> Json<Value> {
    let d = me.store.data.read().await;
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
async fn put_telegram(Extension(me): Extension<Me>, Json(p): Json<TgPut>) -> Json<Value> {
    {
        let mut d = me.store.data.write().await;
        // format d'un jeton Telegram : chiffres, deux-points, lettres/chiffres/_/- (il est placé dans une adresse)
        if let Some(t) = p.token.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
            if clean::telegram_token_ok(&t) {
                d.telegram.token = t;
            }
        }
        if let Some(c) = p.chat_id.map(|c| c.trim().to_string()) {
            if clean::telegram_chat_ok(&c) {
                d.telegram.chat_id = c;
            }
        }
        if let Some(l) = p.lang.filter(|l| l == "fr" || l == "en") {
            d.telegram.lang = l;
        }
        me.store.save(&mut d);
    }
    get_telegram(Extension(me)).await
}

async fn detect_telegram(State(st): State<AppState>, Extension(me): Extension<Me>) -> ApiResult {
    let token = me.store.data.read().await.telegram.token.clone();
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
        let mut d = me.store.data.write().await;
        d.telegram.chat_id = id.clone();
        me.store.save(&mut d);
    }
    Ok(Json(json!({ "chat_id": id, "name": name })))
}

async fn test_telegram(State(st): State<AppState>, Extension(me): Extension<Me>) -> ApiResult {
    let en = me.store.data.read().await.telegram.lang == "en";
    send_telegram(&st, &me.store, if en { "✅ <b>NidPie</b> is connected. Your price alerts will arrive here." } else { "✅ <b>NidPie</b> est bien connecté. Vos alertes de prix arriveront ici." })
        .await
        .map(|_| Json(json!({ "ok": true })))
        .map_err(|e| err(StatusCode::BAD_GATEWAY, e))
}

async fn send_telegram(st: &AppState, store: &Store, text: &str) -> Result<(), String> {
    let tg = store.data.read().await.telegram.clone();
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
        for id in user_ids(&st).await {
            let store = st.spaces.get(&id).await;
            alarm_for(&st, &store).await;
        }
    }
}

async fn alarm_for(st: &AppState, store: &Store) {
    let symbols: Vec<String> = {
        let d = store.data.read().await;
        let mut s: Vec<String> = d.alarms.iter().filter(|a| a.active).map(|a| a.symbol.clone()).collect();
        s.sort();
        s.dedup();
        s
    };
    if symbols.is_empty() {
        return;
    }
    let quotes = st.market.quotes(&symbols).await;
    let mut fired: Vec<(Alarm, f64, String, f64)> = vec![];
    {
        let mut d = store.data.write().await;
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
            store.save(&mut d);
        }
    }
    let en = store.data.read().await.telegram.lang == "en";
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
            if let Err(e) = send_telegram(st, store, m).await {
                println!("[telegram] {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn comptes() {
        assert!(crate::accounts::valid_username("marie.d-2"));
        assert!(!crate::accounts::valid_username("ab"));
        assert!(!crate::accounts::valid_username("../owner"));
        assert!(!crate::accounts::valid_username("é tienne"));
        assert!(crate::accounts::valid_password("12345678"));
        assert!(!crate::accounts::valid_password("1234567"));
        let h = crate::accounts::hash_password("correct horse");
        assert!(h.starts_with("$argon2id$"));
        assert!(crate::accounts::check_password("correct horse", &h));
        assert!(!crate::accounts::check_password("wrong horse", &h));
        assert!(!crate::accounts::check_password("", ""), "un compte sans mot de passe ne s'ouvre jamais par mot de passe");
        let t = crate::accounts::random_token();
        assert_eq!(t.len(), 64);
        assert_ne!(t, crate::accounts::random_token());
        assert_eq!(crate::accounts::token_hash(&t).len(), 64);
        assert_ne!(crate::accounts::token_hash(&t), t);
    }

    #[test]
    fn achats_dca() {
        use crate::store::Op;
        let op = |kind: &str, qty: f64, price: Option<f64>, fee: Option<f64>| Op { id: String::new(), date: String::new(), kind: kind.into(), qty, price, fee, platform: String::new(), note: String::new() };
        let mut p = crate::store::Position { id: "x".into(), symbol: "BTC".into(), name: String::new(), qty: 0.0, cost: None, note: String::new(), platform: String::new(), ops: vec![], wallets: vec![] };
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
