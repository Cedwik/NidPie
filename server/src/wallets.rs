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

/// Réseaux et jetons pris en charge : (réseau, jeton, contrat ou « mint », décimales, nom affiché).
/// Le jeton sert aussi de ticker pour retrouver le cours (« native » : monnaie du réseau).
pub const ASSETS: &[(&str, &str, &str, u32, &str)] = &[
    ("btc", "native", "", 8, "Bitcoin"),
    ("eth", "native", "", 18, "Ether"),
    ("eth", "USDC", "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", 6, "USDC (Ethereum)"),
    ("eth", "USDT", "0xdAC17F958D2ee523a2206206994597C13D831ec7", 6, "USDT (Ethereum)"),
    ("eth", "STETH", "0xae7ab96520DE3A18E5e111B5EaAb095312D7fE84", 18, "stETH (ETH staké chez Lido)"),
    ("eth", "WSTETH", "0x7f39C581F595B53c5cb19bD0b3f8dA6c935E2Ca0", 18, "wstETH (ETH staké chez Lido)"),
    ("eth", "CBETH", "0xBe9895146f7AF43049ca1c1AE358B0541Ea49704", 18, "cbETH (ETH staké Coinbase)"),
    ("eth", "RETH", "0xae78736Cd615f374D3085123A210448E74Fc6393", 18, "rETH (ETH staké Rocket Pool)"),
    ("eth", "WETH", "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2", 18, "WETH (Ether emballé)"),
    ("eth", "WBTC", "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", 8, "WBTC (Bitcoin sur Ethereum)"),
    ("eth", "CBBTC", "0xcbB7C0000aB88B473b1f5aFd9ef808440eed33Bf", 8, "cbBTC (Bitcoin Coinbase)"),
    ("eth", "LINK", "0x514910771AF9Ca656af840dff83E8264EcF986CA", 18, "Chainlink"),
    ("eth", "UNI", "0x1f9840a85d5aF5bf1D1762F925BDADdC4201F984", 18, "Uniswap"),
    ("eth", "DAI", "0x6B175474E89094C44Da98b954EedeAC495271d0F", 18, "DAI"),
    ("eth", "SHIB", "0x95aD61b0a150d79219dCF64E1E6Cc01f0B64C4cE", 18, "Shiba Inu"),
    ("eth", "PEPE", "0x6982508145454Ce325dDbE47a25d4ec3d2311933", 18, "Pepe"),
    ("bsc", "native", "", 18, "BNB"),
    ("bsc", "CAKE", "0x0E09FaBB73Bd3Ade0a17ECC321fD13a19e81cE82", 18, "CAKE (BNB Chain)"),
    ("bsc", "USDT", "0x55d398326f99059fF775485246999027B3197955", 18, "USDT (BNB Chain)"),
    ("bsc", "USDC", "0x8AC76a51cc950d9822D68b83fE1Ad97B32Cd580d", 18, "USDC (BNB Chain)"),
    ("bsc", "FDUSD", "0xc5f0f7b66764F6ec8C8Dff7BA683102295E16409", 18, "FDUSD (BNB Chain)"),
    ("bsc", "WBNB", "0xbb4CdB9CBd36B01bD8cBaEBF2De08d9173bc095c", 18, "WBNB (BNB emballé)"),
    ("bsc", "SLISBNB", "0xB0b84D294e0C75A6abe60171b70edEb2EFd14A1B", 18, "slisBNB (BNB staké Lista)"),
    ("bsc", "ETH", "0x2170Ed0880ac9A755fd29B2688956BD959F933F8", 18, "ETH (BNB Chain)"),
    ("bsc", "BTCB", "0x7130d2A12B9BCbFAe4f2634d864A1Ee1Ce3Ead9c", 18, "BTCB (Bitcoin sur BNB Chain)"),
    ("bsc", "XRP", "0x1D2F0da169ceB9fC7B3144628dB156f3F6c60dBE", 18, "XRP (BNB Chain)"),
    ("bsc", "DOGE", "0xbA2aE424d960c26247Dd6c32edC70B295c744C43", 8, "DOGE (BNB Chain)"),
    ("bsc", "ADA", "0x3EE2200Efb3400fAbB9AacF31297cBdD1d435D47", 18, "ADA (BNB Chain)"),
    ("sol", "native", "", 9, "Solana"),
    ("sol", "staked", "", 9, "SOL stakés (comptes de staking)"),
    ("sol", "USDC", "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v", 6, "USDC (Solana)"),
    ("sol", "USDT", "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB", 6, "USDT (Solana)"),
    ("sol", "JITOSOL", "J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn", 9, "JitoSOL (SOL staké Jito)"),
    ("sol", "MSOL", "mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So", 9, "mSOL (SOL staké Marinade)"),
    ("sol", "BSOL", "bSo13r4TkiE4KumL71LsHTPpL2euBYLFx6h9HP3piy1", 9, "bSOL (SOL staké BlazeStake)"),
    ("sol", "JUP", "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN", 6, "Jupiter"),
    ("sol", "BONK", "DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263", 5, "Bonk"),
    ("sol", "WIF", "EKpQGSJtjMFqKZ9KQanSqYXRcF8fBopzLHYxdM65zcjm", 6, "dogwifhat"),
    ("tao", "native", "", 9, "TAO (Bittensor, libre + staké)"),
];

/// Ticker du cours correspondant (BTC, ETH, STETH…).
pub fn ticker(chain: &str, asset: &str) -> String {
    match (chain, asset) {
        ("btc", _) => "BTC".into(),
        ("eth", "native") => "ETH".into(),
        ("bsc", "native") => "BNB".into(),
        ("sol", "native" | "staked") => "SOL".into(),
        ("tao", _) => "TAO".into(),
        _ => asset.to_string(),
    }
}

pub fn asset(chain: &str, asset: &str) -> Option<&'static (&'static str, &'static str, &'static str, u32, &'static str)> {
    ASSETS.iter().find(|a| a.0 == chain && a.1 == asset)
}

const ETH_RPC: &str = "https://ethereum-rpc.publicnode.com";
const BSC_RPC: &str = "https://bsc-rpc.publicnode.com";
const SOL_RPC: &str = "https://api.mainnet-beta.solana.com";
const SPL_TOKEN: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const STAKE_PROGRAM: &str = "Stake11111111111111111111111111111111111111";

/// Vérifie la forme de l'adresse avant toute requête (jamais d'adresse arbitraire dans une URL).
pub fn valid_address(chain: &str, a: &str) -> bool {
    let a = a.trim();
    match chain {
        "btc" => (a.len() >= 26 && a.len() <= 120) && !a.starts_with("0x") && a.chars().all(|c| c.is_ascii_alphanumeric()),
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
        "sol" if asset_id == "staked" => sol_staked(http, address).await,
        "sol" if !contract.is_empty() => Ok(sol_tokens(http, address, Some(contract)).await?.iter().map(|t| t.1).sum()),
        "sol" => {
            let v: Value = post_json(http, SOL_RPC, json!({ "jsonrpc": "2.0", "id": 1, "method": "getBalance", "params": [address] })).await?;
            v["result"]["value"].as_u64().map(|l| l as f64 / scale).ok_or_else(|| "réponse inattendue du nœud Solana".into())
        }
        "tao" => tao_account(http, address, tao_key).await.map(|t| t.2),
        _ => Err("réseau non pris en charge".into()),
    }
}

/// Bittensor : (libre, staké, total) en TAO.
async fn tao_account(http: &reqwest::Client, address: &str, tao_key: &str) -> Result<(f64, f64, f64), String> {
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
        return Ok((0.0, 0.0, 0.0)); // adresse jamais utilisée
    }
    let num = |k: &str| row[k].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| row[k].as_f64());
    let total = num("balance_total").ok_or("réponse inattendue de Taostats")? / 1e9;
    let free = num("balance_free").map(|x| x / 1e9).unwrap_or(f64::NAN);
    let staked = num("balance_staked").map(|x| x / 1e9).unwrap_or(f64::NAN);
    Ok((free, staked, total))
}

/// Jetons SPL d'une adresse Solana : (mint, quantité, décimales). Avec `mint`, seulement ce jeton.
async fn sol_tokens(http: &reqwest::Client, address: &str, mint: Option<&str>) -> Result<Vec<(String, f64, u32)>, String> {
    let filter = match mint {
        Some(m) => json!({ "mint": m }),
        None => json!({ "programId": SPL_TOKEN }),
    };
    let v = post_json(http, SOL_RPC, json!({ "jsonrpc": "2.0", "id": 1, "method": "getTokenAccountsByOwner", "params": [address, filter, { "encoding": "jsonParsed" }] })).await?;
    if let Some(e) = v.get("error") {
        return Err(format!("nœud Solana : {}", e["message"].as_str().unwrap_or("erreur")));
    }
    let mut out: Vec<(String, f64, u32)> = Vec::new();
    for acc in v["result"]["value"].as_array().ok_or("réponse inattendue du nœud Solana")? {
        let info = &acc["account"]["data"]["parsed"]["info"];
        let (Some(m), Some(amt)) = (info["mint"].as_str(), info["tokenAmount"]["amount"].as_str()) else { continue };
        let dec = info["tokenAmount"]["decimals"].as_u64().unwrap_or(0) as u32;
        let q = amt.parse::<f64>().unwrap_or(0.0) / 10f64.powi(dec as i32);
        match out.iter_mut().find(|x| x.0 == m) {
            Some(x) => x.1 += q,
            None => out.push((m.to_string(), q, dec)),
        }
    }
    Ok(out)
}

/// SOL placés dans des comptes de staking dont l'adresse est le gestionnaire (cas de Ledger Live, Phantom…).
async fn sol_staked(http: &reqwest::Client, address: &str) -> Result<f64, String> {
    let v = post_json(http, SOL_RPC, json!({ "jsonrpc": "2.0", "id": 1, "method": "getProgramAccounts", "params": [STAKE_PROGRAM, {
        "encoding": "base64", "dataSlice": { "offset": 0, "length": 0 },
        "filters": [{ "dataSize": 200 }, { "memcmp": { "offset": 12, "bytes": address } }]
    }] })).await?;
    if v.get("error").is_some() {
        return Err("ce nœud public ne donne pas les comptes de staking".into());
    }
    let list = v["result"].as_array().ok_or("réponse inattendue du nœud Solana")?;
    Ok(list.iter().filter_map(|a| a["account"]["lamports"].as_u64()).sum::<u64>() as f64 / 1e9)
}

/// Ce qu'on trouve sur une adresse : une ligne par actif.
#[derive(serde::Serialize, Clone, Debug)]
pub struct Found {
    pub chain: String,
    /// identifiant de jeton suivable (vide : affiché seulement, pas suivable)
    pub asset: String,
    pub ticker: String,
    pub label: String,
    pub balance: f64,
    pub note: String,
}

fn found(chain: &str, asset: &str, label: &str, balance: f64, note: &str) -> Found {
    Found { chain: chain.into(), asset: asset.into(), ticker: ticker(chain, asset), label: label.into(), balance, note: note.into() }
}

/// Tout ce qui est lisible sur une adresse : monnaie du réseau, jetons connus, staking.
/// La monnaie du réseau est toujours renvoyée (même à zéro), les jetons seulement s'il y en a.
pub async fn explore(http: &reqwest::Client, chain: &str, address: &str, tao_key: &str) -> Result<Vec<Found>, String> {
    let address = address.trim();
    if !valid_address(chain, address) {
        return Err("adresse invalide pour ce réseau".into());
    }
    if std::env::var("VIGIE_MOCK").is_ok_and(|v| v == "1") {
        let mut out = Vec::new();
        for a in ASSETS.iter().filter(|a| a.0 == chain) {
            let h = format!("{address}{}", a.1).bytes().fold(7u64, |x, b| x.wrapping_mul(31).wrapping_add(b as u64));
            if a.1 == "native" || h % 3 == 0 {
                out.push(found(chain, a.1, a.4, ((h % 5000) as f64 + 1.0) / 1000.0, ""));
            }
        }
        if chain == "sol" {
            out.push(found(chain, "", "Jeton inconnu (4k3D…X9pq)", 1234.5, "jeton sans cours connu"));
        }
        return Ok(out);
    }
    match chain {
        "btc" => Ok(vec![found("btc", "native", "Bitcoin", balance(http, "btc", address, "native", "").await?, "")]),
        "eth" | "bsc" => {
            let rpc = if chain == "eth" { ETH_RPC } else { BSC_RPC };
            let list: Vec<_> = ASSETS.iter().filter(|a| a.0 == chain).collect();
            let addr = address.trim_start_matches("0x").to_lowercase();
            let reqs: Vec<Value> = list
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    if a.2.is_empty() {
                        json!({ "jsonrpc": "2.0", "id": i, "method": "eth_getBalance", "params": [address, "latest"] })
                    } else {
                        json!({ "jsonrpc": "2.0", "id": i, "method": "eth_call", "params": [{ "to": a.2, "data": format!("0x70a08231{addr:0>64}") }, "latest"] })
                    }
                })
                .collect();
            // une seule requête groupée ; si le nœud la refuse, une par une
            let mut raw: Vec<Option<String>> = vec![None; list.len()];
            match post_json(http, rpc, Value::Array(reqs.clone())).await {
                Ok(Value::Array(rs)) => {
                    for r in rs {
                        if let (Some(i), Some(x)) = (r["id"].as_u64(), r["result"].as_str()) {
                            if let Some(slot) = raw.get_mut(i as usize) {
                                *slot = Some(x.to_string());
                            }
                        }
                    }
                }
                _ => {
                    for (i, q) in reqs.into_iter().enumerate() {
                        if let Ok(x) = evm_call(http, rpc, q["method"].as_str().unwrap_or(""), q["params"].clone()).await {
                            raw[i] = Some(x);
                        }
                    }
                }
            }
            if raw[0].is_none() {
                return Err("le nœud public n'a pas répondu".into());
            }
            let mut out = Vec::new();
            for (a, r) in list.iter().zip(raw) {
                let Some(q) = r.and_then(|x| hex_to_f64(&x).ok()).map(|x| x / 10f64.powi(a.3 as i32)) else { continue };
                if a.1 == "native" || q > 0.0 {
                    out.push(found(chain, a.1, a.4, q, ""));
                }
            }
            Ok(out)
        }
        "sol" => {
            let mut out = vec![found("sol", "native", "Solana", balance(http, "sol", address, "native", "").await?, "")];
            match sol_staked(http, address).await {
                Ok(s) if s > 0.0 => out.push(found("sol", "staked", "SOL stakés", s, "")),
                Ok(_) => {}
                Err(e) => out.push(found("sol", "", "SOL stakés", f64::NAN, &e)),
            }
            for (mint, q, _) in sol_tokens(http, address, None).await? {
                if q <= 0.0 {
                    continue;
                }
                match ASSETS.iter().find(|a| a.0 == "sol" && a.2 == mint) {
                    Some(a) => out.push(found("sol", a.1, a.4, q, "")),
                    None => {
                        let short = format!("{}…{}", &mint[..4.min(mint.len())], &mint[mint.len().saturating_sub(4)..]);
                        out.push(found("sol", "", &format!("Jeton inconnu ({short})"), q, "jeton sans cours connu"));
                    }
                }
            }
            Ok(out)
        }
        "tao" => {
            if tao_key.is_empty() {
                return Err("clé Taostats manquante".into());
            }
            let (free, staked, total) = tao_account(http, address, tao_key).await?;
            let note = if free.is_finite() && staked.is_finite() { format!("libre {free:.4} · staké {staked:.4}") } else { String::new() };
            Ok(vec![found("tao", "native", "TAO (libre + staké)", total, &note)])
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
        assert!(!valid_address("btc", "0x00000000219ab540356cBB839Cbe05303d7705Fa"));
        assert_eq!(ticker("sol", "staked"), "SOL");
        assert_eq!(ticker("eth", "STETH"), "STETH");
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
