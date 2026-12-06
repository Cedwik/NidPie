//! Lecture des soldes d'adresses publiques (Ledger ou autre portefeuille), en lecture seule.
//! Aucune clé privée, aucune phrase de récupération : une adresse publique ou une clé publique
//! étendue (xpub / ypub / zpub) permet seulement de regarder.
//!
//! Sources : mempool.space (Bitcoin), nœuds publics publicnode.com (Ethereum, BNB Smart Chain),
//! nœud public de Solana, API Taostats (Bittensor, clé gratuite de l'utilisateur).
use bitcoin::bip32::{ChildNumber, Xpub};
use bitcoin::{Address, CompressedPublicKey, Network};
use serde_json::{Value, json};
use std::str::FromStr;
use std::time::Duration;

/// Réseaux et jetons pris en charge : (réseau, jeton, contrat, décimales, nom affiché).
pub const ASSETS: &[(&str, &str, &str, u32, &str)] = &[
    ("btc", "native", "", 8, "Bitcoin"),
    ("eth", "native", "", 18, "Ether"),
    ("eth", "USDC", "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", 6, "USDC (Ethereum)"),
    ("eth", "USDT", "0xdAC17F958D2ee523a2206206994597C13D831ec7", 6, "USDT (Ethereum)"),
    ("bsc", "native", "", 18, "BNB"),
    ("bsc", "CAKE", "0x0E09FaBB73Bd3Ade0a17ECC321fD13a19e81cE82", 18, "CAKE (BNB Chain)"),
    ("bsc", "USDT", "0x55d398326f99059fF775485246999027B3197955", 18, "USDT (BNB Chain)"),
    ("bsc", "USDC", "0x8AC76a51cc950d9822D68b83fE1Ad97B32Cd580d", 18, "USDC (BNB Chain)"),
    ("sol", "native", "", 9, "Solana"),
    ("tao", "native", "", 9, "TAO (Bittensor, libre + staké)"),
];

pub fn asset(chain: &str, asset: &str) -> Option<&'static (&'static str, &'static str, &'static str, u32, &'static str)> {
    ASSETS.iter().find(|a| a.0 == chain && a.1 == asset)
}

const ETH_RPC: &str = "https://ethereum-rpc.publicnode.com";
const BSC_RPC: &str = "https://bsc-rpc.publicnode.com";
const SOL_RPC: &str = "https://api.mainnet-beta.solana.com";

/// Vérifie la forme de l'adresse avant toute requête (jamais d'adresse arbitraire dans une URL).
pub fn valid_address(chain: &str, a: &str) -> bool {
    let a = a.trim();
    match chain {
        "btc" => (a.len() >= 26 && a.len() <= 120) && a.chars().all(|c| c.is_ascii_alphanumeric()),
        "eth" | "bsc" => a.len() == 42 && a.starts_with("0x") && a[2..].chars().all(|c| c.is_ascii_hexdigit()),
        "sol" => (32..=44).contains(&a.len()) && bitcoin::base58::decode(a).is_ok_and(|b| b.len() == 32),
        "tao" => (46..=50).contains(&a.len()) && a.starts_with('5') && bitcoin::base58::decode(a).is_ok(),
        _ => false,
    }
}

/// Solde (en unités, ex. BTC) d'une adresse ou d'une clé publique étendue.
pub async fn balance(http: &reqwest::Client, chain: &str, address: &str, asset_id: &str, tao_key: &str) -> Result<f64, String> {
    let address = address.trim();
    if !valid_address(chain, address) {
        return Err("adresse invalide pour ce réseau".into());
    }
    let (_, _, contract, dec, _) = *asset(chain, asset_id).ok_or("jeton non pris en charge")?;
    if std::env::var("VIGIE_MOCK").is_ok_and(|v| v == "1") {
        // mode simulé (essais sans Internet) : solde stable déduit de l'adresse
        let h = address.bytes().fold(7u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
        return Ok(((h % 5000) as f64 + 1.0) / if dec >= 18 { 100.0 } else { 1000.0 });
    }
    let scale = 10f64.powi(dec as i32);
    match chain {
        "btc" => btc_balance(http, address).await.map(|sats| sats as f64 / scale),
        "eth" | "bsc" => {
            let rpc = if chain == "eth" { ETH_RPC } else { BSC_RPC };
            let raw = if contract.is_empty() {
                evm_call(http, rpc, "eth_getBalance", json!([address, "latest"])).await?
            } else {
                let data = format!("0x70a08231{:0>64}", address.trim_start_matches("0x").to_lowercase());
                evm_call(http, rpc, "eth_call", json!([{ "to": contract, "data": data }, "latest"])).await?
            };
            Ok(hex_to_f64(&raw)? / scale)
        }
        "sol" => {
            let v: Value = post_json(http, SOL_RPC, json!({ "jsonrpc": "2.0", "id": 1, "method": "getBalance", "params": [address] })).await?;
            v["result"]["value"].as_u64().map(|l| l as f64 / scale).ok_or_else(|| "réponse inattendue du nœud Solana".into())
        }
        "tao" => {
            if tao_key.is_empty() {
                return Err("clé Taostats manquante".into());
            }
            let url = format!("https://api.taostats.io/api/account/latest/v1?address={address}&network=finney");
            let r = http.get(url).header("Authorization", tao_key).send().await.map_err(|e| e.without_url().to_string())?;
            if r.status() == 401 || r.status() == 403 {
                return Err("clé Taostats refusée".into());
            }
            if !r.status().is_success() {
                return Err(format!("Taostats a répondu {}", r.status()));
            }
            let v: Value = r.json().await.map_err(|e| e.without_url().to_string())?;
            let row = &v["data"][0];
            if row.is_null() {
                return Ok(0.0); // adresse jamais utilisée
            }
            let total = row["balance_total"].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| row["balance_total"].as_f64()).ok_or("réponse inattendue de Taostats")?;
            Ok(total / scale)
        }
        _ => Err("réseau non pris en charge".into()),
    }
}

async fn post_json(http: &reqwest::Client, url: &str, body: Value) -> Result<Value, String> {
    let r = http.post(url).json(&body).send().await.map_err(|e| e.without_url().to_string())?;
    if !r.status().is_success() {
        return Err(format!("le nœud public a répondu {}", r.status()));
    }
    r.json().await.map_err(|e| e.without_url().to_string())
}

async fn evm_call(http: &reqwest::Client, rpc: &str, method: &str, params: Value) -> Result<String, String> {
    let v = post_json(http, rpc, json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })).await?;
    if let Some(e) = v.get("error") {
        return Err(format!("nœud public : {}", e["message"].as_str().unwrap_or("erreur")));
    }
    v["result"].as_str().map(|s| s.to_string()).ok_or_else(|| "réponse inattendue du nœud".into())
}

fn hex_to_f64(h: &str) -> Result<f64, String> {
    let h = h.trim_start_matches("0x").trim_start_matches('0');
    if h.is_empty() {
        return Ok(0.0);
    }
    if h.len() > 32 {
        return Err("solde hors limites".into());
    }
    u128::from_str_radix(h, 16).map(|x| x as f64).map_err(|_| "réponse illisible".into())
}

// ---------------------------------------------------------------- Bitcoin
async fn btc_address(http: &reqwest::Client, a: &str) -> Result<(i64, u64), String> {
    let url = format!("https://mempool.space/api/address/{a}");
    let r = http.get(url).send().await.map_err(|e| e.without_url().to_string())?;
    if r.status() == 429 {
        return Err("mempool.space limite les requêtes : nouvel essai plus tard".into());
    }
    if !r.status().is_success() {
        return Err(format!("mempool.space a répondu {}", r.status()));
    }
    let v: Value = r.json().await.map_err(|e| e.without_url().to_string())?;
    let g = |k: &str, f: &str| v[k][f].as_i64().unwrap_or(0);
    let bal = g("chain_stats", "funded_txo_sum") - g("chain_stats", "spent_txo_sum") + g("mempool_stats", "funded_txo_sum") - g("mempool_stats", "spent_txo_sum");
    let txs = (g("chain_stats", "tx_count") + g("mempool_stats", "tx_count")) as u64;
    Ok((bal, txs))
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Wpkh,
    ShWpkh,
    Pkh,
}

/// Lit une clé publique étendue (xpub, ypub ou zpub) et devine le type d'adresses quand c'est possible.
fn parse_ext(s: &str) -> Result<(Xpub, Option<Kind>), String> {
    let mut raw = bitcoin::base58::decode_check(s).map_err(|_| "clé publique étendue illisible")?;
    if raw.len() != 78 {
        return Err("clé publique étendue illisible".into());
    }
    let kind = match &raw[0..4] {
        [0x04, 0x88, 0xB2, 0x1E] => None,                 // xpub : type à deviner
        [0x04, 0x9D, 0x7C, 0xB2] => Some(Kind::ShWpkh),   // ypub
        [0x04, 0xB2, 0x47, 0x46] => Some(Kind::Wpkh),     // zpub
        _ => return Err("seules les clés xpub, ypub et zpub du réseau principal sont acceptées".into()),
    };
    raw[0..4].copy_from_slice(&[0x04, 0x88, 0xB2, 0x1E]);
    let x = Xpub::decode(&raw).map_err(|_| "clé publique étendue illisible")?;
    Ok((x, kind))
}

fn derive(x: &Xpub, kind: Kind, chain: u32, i: u32) -> Result<String, String> {
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let path = [ChildNumber::from_normal_idx(chain).map_err(|e| e.to_string())?, ChildNumber::from_normal_idx(i).map_err(|e| e.to_string())?];
    let child = x.derive_pub(&secp, &path).map_err(|e| e.to_string())?;
    let pk = CompressedPublicKey(child.public_key);
    Ok(match kind {
        Kind::Wpkh => Address::p2wpkh(&pk, Network::Bitcoin),
        Kind::ShWpkh => Address::p2shwpkh(&pk, Network::Bitcoin),
        Kind::Pkh => Address::p2pkh(pk.pubkey_hash(), Network::Bitcoin),
    }
    .to_string())
}

/// Solde en satoshis : une adresse seule, ou toutes les adresses d'un compte (réception et monnaie rendue)
/// jusqu'à 20 adresses inutilisées d'affilée.
async fn btc_balance(http: &reqwest::Client, s: &str) -> Result<i64, String> {
    let ext = ["xpub", "ypub", "zpub"].iter().any(|p| s.starts_with(p));
    if !ext {
        Address::from_str(s).map_err(|_| "adresse Bitcoin invalide")?.require_network(Network::Bitcoin).map_err(|_| "adresse Bitcoin invalide")?;
        return btc_address(http, s).await.map(|x| x.0);
    }
    let (x, kind) = parse_ext(s)?;
    // xpub : on essaie les trois types d'adresses sur la première adresse de réception
    let kind = match kind {
        Some(k) => k,
        None => {
            let mut found = Kind::Wpkh;
            for k in [Kind::Wpkh, Kind::ShWpkh, Kind::Pkh] {
                if btc_address(http, &derive(&x, k, 0, 0)?).await?.1 > 0 {
                    found = k;
                    break;
                }
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
            found
        }
    };
    let mut total = 0i64;
    for (chain, gap) in [(0u32, 20u32), (1, 10)] {
        let mut empty = 0;
        for i in 0..300u32 {
            let (bal, txs) = btc_address(http, &derive(&x, kind, chain, i)?).await?;
            total += bal;
            if txs == 0 {
                empty += 1;
                if empty >= gap {
                    break;
                }
            } else {
                empty = 0;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adresses() {
        assert!(valid_address("eth", "0x00000000219ab540356cBB839Cbe05303d7705Fa"));
        assert!(!valid_address("eth", "0x123"));
        assert!(!valid_address("eth", "0x00000000219ab540356cBB839Cbe05303d7705F/"));
        assert!(valid_address("btc", "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"));
        assert!(!valid_address("btc", "bc1q../../x"));
        assert!(valid_address("sol", "So11111111111111111111111111111111111111112"));
        assert!(!valid_address("sol", "abc"));
        assert_eq!(hex_to_f64("0x0").unwrap(), 0.0);
        assert_eq!(hex_to_f64("0xde0b6b3a7640000").unwrap(), 1e18);
    }
    #[test]
    fn derivation_bip84() {
        // vecteur de test officiel BIP84 (phrase « abandon … about ») : première adresse de réception
        let zpub = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
        let (x, k) = parse_ext(zpub).unwrap();
        assert_eq!(k, Some(Kind::Wpkh));
        assert_eq!(derive(&x, Kind::Wpkh, 0, 0).unwrap(), "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu");
        assert_eq!(derive(&x, Kind::Wpkh, 1, 0).unwrap(), "bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el");
    }
}
