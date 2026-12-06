//! Comptes utilisateurs : identifiants, mots de passe (argon2id), sessions.
//! Chaque compte a ses propres données (liste, alarmes, portefeuille…) dans son propre fichier.
//! Le compte « owner » est celui du propriétaire du serveur : ses données sont l'ancien vigie.json,
//! et le code d'accès (VIGIE_CODE) l'ouvre toujours.
use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tokio::sync::RwLock;

pub const OWNER: &str = "owner";
/// au-delà, les inscriptions sont refusées (protège le disque du serveur)
pub const MAX_USERS: usize = 500;
const MAX_SESSIONS_PER_USER: usize = 20;
/// une session inutilisée pendant ce temps expire
const SESSION_IDLE: i64 = 180 * 24 * 3600;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Account {
    pub id: String,
    /// identifiant de connexion ("" pour le propriétaire tant qu'il n'en a pas choisi)
    #[serde(default)]
    pub username: String,
    /// empreinte argon2id du mot de passe ("" = pas de mot de passe)
    #[serde(default)]
    pub pass: String,
    #[serde(default)]
    pub created: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Session {
    /// empreinte SHA-256 du jeton : le jeton lui-même n'est jamais enregistré
    pub hash: String,
    pub user: String,
    pub created: i64,
    pub last: i64,
    #[serde(default)]
    pub label: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AccountsData {
    #[serde(default)]
    pub users: Vec<Account>,
    #[serde(default)]
    pub sessions: Vec<Session>,
    #[serde(default = "yes")]
    pub open_signup: bool,
}
fn yes() -> bool {
    true
}
impl Default for AccountsData {
    fn default() -> Self {
        AccountsData { users: vec![], sessions: vec![], open_signup: true }
    }
}

pub struct Accounts {
    path: PathBuf,
    pub data: RwLock<AccountsData>,
}

impl Accounts {
    pub fn open(dir: &str) -> Accounts {
        let path = PathBuf::from(dir).join("accounts.json");
        let mut data = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<AccountsData>(&s).ok()).unwrap_or_default();
        if !data.users.iter().any(|u| u.id == OWNER) {
            data.users.insert(0, Account { id: OWNER.into(), username: String::new(), pass: String::new(), created: crate::store::now() });
        }
        let a = Accounts { path, data: RwLock::new(data) };
        a.write(&a.data.try_read().expect("comptes"));
        a
    }

    /// Écriture atomique, lisible par le seul propriétaire (contient les empreintes des mots de passe).
    pub fn write(&self, d: &AccountsData) {
        if let Ok(json) = serde_json::to_string_pretty(d) {
            let tmp = self.path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
                }
                let _ = std::fs::rename(&tmp, &self.path);
            }
        }
    }

    /// Compte correspondant à un jeton de session (et note la date d'utilisation).
    pub async fn session_user(&self, token: &str) -> Option<String> {
        let h = token_hash(token);
        let now = crate::store::now();
        {
            let d = self.data.read().await;
            let s = d.sessions.iter().find(|s| s.hash == h)?;
            if now - s.last < 3600 {
                return Some(s.user.clone());
            }
        }
        // plus d'une heure depuis la dernière mise à jour : on la rafraîchit (et on fait le ménage)
        let mut d = self.data.write().await;
        d.sessions.retain(|s| now - s.last < SESSION_IDLE);
        let user = {
            let s = d.sessions.iter_mut().find(|s| s.hash == h)?;
            s.last = now;
            s.user.clone()
        };
        self.write(&d);
        Some(user)
    }

    /// Crée une session et renvoie le jeton (à garder par le client, jamais enregistré en clair ici).
    pub async fn new_session(&self, user: &str, label: &str) -> String {
        let token = random_token();
        let now = crate::store::now();
        let mut d = self.data.write().await;
        d.sessions.push(Session { hash: token_hash(&token), user: user.into(), created: now, last: now, label: label.chars().take(60).collect() });
        // au plus N sessions par compte : les plus anciennes tombent
        let mut mine: Vec<(i64, String)> = d.sessions.iter().filter(|s| s.user == user).map(|s| (s.last, s.hash.clone())).collect();
        if mine.len() > MAX_SESSIONS_PER_USER {
            mine.sort();
            let drop: Vec<String> = mine[..mine.len() - MAX_SESSIONS_PER_USER].iter().map(|x| x.1.clone()).collect();
            d.sessions.retain(|s| !drop.contains(&s.hash));
        }
        self.write(&d);
        token
    }
}

pub fn token_hash(token: &str) -> String {
    let mut h = Sha256::new();
    h.update(token.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Jeton de session : 32 octets aléatoires du système, en hexadécimal (64 caractères).
pub fn random_token() -> String {
    use rand::RngCore;
    let mut b = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Identifiant accepté : 3 à 32 caractères, lettres, chiffres, point, tiret, souligné.
pub fn valid_username(u: &str) -> bool {
    (3..=32).contains(&u.chars().count()) && u.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Mot de passe accepté : 8 à 200 caractères.
pub fn valid_password(p: &str) -> bool {
    (8..=200).contains(&p.chars().count())
}

/// Calcul lent volontairement (argon2id) : à lancer hors du fil principal (spawn_blocking).
pub fn hash_password(p: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(p.as_bytes(), &salt).map(|h| h.to_string()).unwrap_or_default()
}

pub fn check_password(p: &str, stored: &str) -> bool {
    if stored.is_empty() {
        return false;
    }
    PasswordHash::new(stored).map(|h| Argon2::default().verify_password(p.as_bytes(), &h).is_ok()).unwrap_or(false)
}

/// Empreinte factice : vérifiée quand l'identifiant n'existe pas, pour que la durée de la réponse
/// ne révèle pas si un compte existe.
pub fn dummy_hash() -> &'static str {
    static H: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    H.get_or_init(|| hash_password("mot-de-passe-factice"))
}

/// Au plus 4 calculs argon2 en même temps : un afflux de connexions ne peut pas épuiser la mémoire du serveur.
static HASH_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);

pub async fn hash_async(p: String) -> String {
    let _slot = HASH_SLOTS.acquire().await;
    tokio::task::spawn_blocking(move || hash_password(&p)).await.unwrap_or_default()
}

pub async fn check_async(p: String, stored: String) -> bool {
    let _slot = HASH_SLOTS.acquire().await;
    tokio::task::spawn_blocking(move || check_password(&p, &stored)).await.unwrap_or(false)
}
