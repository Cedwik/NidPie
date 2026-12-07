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
    ("eth", "LCETH", "0xC4DCB059dD98B45B090Da8982234C61D0b9e84f9", 18, "ETH staké Kiln (Ledger Live, lcETH, en ETH)"),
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
    ("polygon", "native", "", 18, "POL (Polygon)"),
    ("polygon", "USDC", "0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359", 6, "USDC (Polygon)"),
    ("polygon", "USDT", "0xc2132D05D31c914a87C6611C10748AEb04B58e8F", 6, "USDT (Polygon)"),
    ("arbitrum", "native", "", 18, "ETH (Arbitrum)"),
    ("arbitrum", "ARB", "0x912CE59144191C1204E64559FE8253a0e49E6548", 18, "Arbitrum (ARB)"),
    ("arbitrum", "USDC", "0xaf88d065e77c8cC2239327C5EDb3A432268e5831", 6, "USDC (Arbitrum)"),
    ("arbitrum", "USDT", "0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9", 6, "USDT (Arbitrum)"),
    ("base", "native", "", 18, "ETH (Base)"),
    ("base", "USDC", "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913", 6, "USDC (Base)"),
    ("base", "CBBTC", "0xcbB7C0000aB88B473b1f5aFd9ef808440eed33Bf", 8, "cbBTC (Base)"),
    ("optimism", "native", "", 18, "ETH (Optimism)"),
    ("optimism", "OP", "0x4200000000000000000000000000000000000042", 18, "Optimism (OP)"),
    ("optimism", "USDC", "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85", 6, "USDC (Optimism)"),
    ("avax", "native", "", 18, "AVAX (Avalanche)"),
    ("avax", "USDC", "0xB97EF9Ef8734C71904D8002F8b6Bc66Dd9c48a6E", 6, "USDC (Avalanche)"),
    ("avax", "USDT", "0x9702230A8Ea53601f5cD2dc00fDBc13d4dF4A8c7", 6, "USDT (Avalanche)"),
    ("ltc", "native", "", 8, "Litecoin"),
    ("doge", "native", "", 8, "Dogecoin"),
    ("xrp", "native", "", 6, "XRP"),
    ("tron", "native", "", 6, "TRX (Tron)"),
    ("tron", "USDT", "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", 6, "USDT (Tron)"),
    ("atom", "native", "", 6, "ATOM (Cosmos)"),
    ("atom", "staked", "", 6, "ATOM stakés"),
    ("ada", "native", "", 6, "Cardano (ADA, récompenses comprises)"),
    ("xlm", "native", "", 7, "Stellar (XLM)"),
    ("ton", "native", "", 9, "Toncoin"),
    ("sui", "native", "", 9, "Sui"),
    ("sui", "staked", "", 9, "SUI stakés"),
    ("aptos", "native", "", 8, "Aptos (APT)"),
    ("dot", "native", "", 10, "Polkadot (DOT, staké compris)"),
    ("near", "native", "", 24, "NEAR"),
    ("near", "staked", "", 24, "NEAR stakés (chez les validateurs)"),
];

/// Ticker du cours correspondant (BTC, ETH, STETH…).
pub fn ticker(chain: &str, asset: &str) -> String {
    match (chain, asset) {
        ("btc", _) => "BTC".into(),
        ("eth", "native") => "ETH".into(),
        ("bsc", "native") => "BNB".into(),
        ("sol", "native" | "staked") => "SOL".into(),
        ("tao", _) => "TAO".into(),
        ("near", _) => "NEAR".into(),
        // jetons qui valent (à peu près) la crypto d'origine : même cours
        ("eth" | "arbitrum" | "base" | "optimism", "WETH" | "STETH" | "LCETH") => "ETH".into(),
        ("bsc", "WBNB") => "BNB".into(),
        (_, "WBTC" | "CBBTC" | "BTCB") => "BTC".into(),
        ("dot", _) => "DOT".into(),
        ("polygon", "native") => "POL".into(),
        ("arbitrum" | "base" | "optimism", "native") => "ETH".into(),
        ("avax", "native") => "AVAX".into(),
        ("ltc", _) => "LTC".into(),
        ("doge", _) => "DOGE".into(),
        ("xrp", _) => "XRP".into(),
        ("tron", "native") => "TRX".into(),
        ("atom", _) => "ATOM".into(),
        ("ada", _) => "ADA".into(),
        ("xlm", _) => "XLM".into(),
        ("ton", _) => "TON".into(),
        ("sui", _) => "SUI".into(),
        ("aptos", _) => "APT".into(),
        _ => asset.to_string(),
    }
}

pub fn asset(chain: &str, asset: &str) -> Option<&'static (&'static str, &'static str, &'static str, u32, &'static str)> {
    ASSETS.iter().find(|a| a.0 == chain && a.1 == asset)
}

/// Réseaux compatibles Ethereum : même format d'adresse 0x, nœud public PublicNode.
pub const EVM: &[(&str, &str)] = &[
    ("eth", "https://ethereum-rpc.publicnode.com"),
    ("bsc", "https://bsc-rpc.publicnode.com"),
    ("polygon", "https://polygon-bor-rpc.publicnode.com"),
    ("arbitrum", "https://arbitrum-one-rpc.publicnode.com"),
    ("base", "https://base-rpc.publicnode.com"),
    ("optimism", "https://optimism-rpc.publicnode.com"),
    ("avax", "https://avalanche-c-chain-rpc.publicnode.com"),
];
/// Fonction lue sur le contrat : solde du jeton, ou valeur en ETH pour les jetons de staking Kiln (Native20).
fn evm_selector(asset: &str) -> &'static str {
    if asset == "LCETH" { "0x3af9e669" } else { "0x70a08231" } // balanceOfUnderlying(address) / balanceOf(address)
}
fn evm_rpc(chain: &str) -> Option<&'static str> {
    EVM.iter().find(|e| e.0 == chain).map(|e| e.1)
}
pub fn is_evm(chain: &str) -> bool {
    evm_rpc(chain).is_some()
}
const SOL_RPC: &str = "https://api.mainnet-beta.solana.com";
const SPL_TOKEN: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const STAKE_PROGRAM: &str = "Stake11111111111111111111111111111111111111";

/// Vérifie la forme de l'adresse avant toute requête (jamais d'adresse arbitraire dans une URL).
fn b58_len(a: &str) -> Option<usize> {
    bitcoin::base58::decode(a).ok().map(|b| b.len())
}

/// Réseaux possibles pour une adresse collée (une adresse 0x vaut pour tous les réseaux compatibles Ethereum).
pub fn detect(a: &str) -> Vec<&'static str> {
    let a = a.trim();
    if valid_address("eth", a) {
        return EVM.iter().map(|e| e.0).collect();
    }
    for c in ["dot", "near", "sui", "ltc", "doge", "tron", "xrp", "atom", "ada", "xlm", "tao", "btc", "sol", "ton"] {
        if valid_address(c, a) {
            return if c == "sui" { vec!["sui", "aptos"] } else { vec![c] };
        }
    }
    Vec::new()
}

pub fn valid_address(chain: &str, a: &str) -> bool {
    let a = a.trim();
    match chain {
        "btc" => {
            let l = a.to_lowercase();
            (l.starts_with("bc1") && (14..=74).contains(&a.len()) && a.chars().all(|c| c.is_ascii_alphanumeric()))
                || ((a.starts_with('1') || a.starts_with('3')) && b58_len(a) == Some(25))
                || ((a.starts_with("xpub") || a.starts_with("ypub") || a.starts_with("zpub")) && (100..=120).contains(&a.len()) && a.chars().all(|c| c.is_ascii_alphanumeric()))
        }
        c if is_evm(c) => a.len() == 42 && a.starts_with("0x") && a[2..].chars().all(|c| c.is_ascii_hexdigit()),
        "sui" | "aptos" => a.len() == 66 && a.starts_with("0x") && a[2..].chars().all(|c| c.is_ascii_hexdigit()),
        "ltc" => (a.starts_with("ltc1") && (40..=70).contains(&a.len()) && a.chars().all(|c| c.is_ascii_alphanumeric())) || (a.len() == 34 && (a.starts_with('L') || a.starts_with('M')) && b58_len(a) == Some(25)),
        "doge" => a.len() == 34 && (a.starts_with('D') || a.starts_with('A') || a.starts_with('9')) && b58_len(a) == Some(25),
        "xrp" => a.starts_with('r') && (25..=35).contains(&a.len()) && a.chars().all(|c| c.is_ascii_alphanumeric() && !"0OIl".contains(c)),
        "tron" => a.len() == 34 && a.starts_with('T') && b58_len(a) == Some(25),
        "atom" => a.starts_with("cosmos1") && (39..=70).contains(&a.len()) && a.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
        "ada" => (a.starts_with("addr1") || a.starts_with("stake1")) && (50..=120).contains(&a.len()) && a.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
        "xlm" => a.len() == 56 && a.starts_with('G') && a.chars().all(|c| c.is_ascii_uppercase() || ('2'..='7').contains(&c)),
        "ton" => (a.len() == 48 && a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) || (a.starts_with("0:") && a.len() == 66 && a[2..].chars().all(|c| c.is_ascii_hexdigit())),
        "sol" => (32..=44).contains(&a.len()) && bitcoin::base58::decode(a).is_ok_and(|b| b.len() == 32),
        "tao" => (46..=50).contains(&a.len()) && a.starts_with('5') && bitcoin::base58::decode(a).is_ok(),
        // NEAR : compte implicite (64 caractères hexadécimaux) ou nom de compte (alice.near)
        "dot" => (46..=48).contains(&a.len()) && a.starts_with('1') && b58_len(a) == Some(35),
        "near" => {
            (a.len() == 64 && a.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()))
                || ((a.ends_with(".near") || a.ends_with(".tg")) && (2..=64).contains(&a.len()) && a.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c)))
        }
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
        c if is_evm(c) => {
            let rpc = evm_rpc(c).unwrap_or_default();
            let raw = if contract.is_empty() {
                evm_call(http, rpc, "eth_getBalance", json!([address, "latest"])).await?
            } else {
                let data = format!("{}{:0>64}", evm_selector(asset_id), address.trim_start_matches("0x").to_lowercase());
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
        "ltc" => {
            let v = get_json(http, &format!("https://litecoinspace.org/api/address/{address}")).await?;
            let f = |k: &str, x: &str| v[k][x].as_i64().unwrap_or(0);
            let sats = f("chain_stats", "funded_txo_sum") - f("chain_stats", "spent_txo_sum") + f("mempool_stats", "funded_txo_sum") - f("mempool_stats", "spent_txo_sum");
            Ok(sats as f64 / scale)
        }
        "doge" => {
            let v = get_json(http, &format!("https://api.blockcypher.com/v1/doge/main/addrs/{address}/balance")).await?;
            v["final_balance"].as_f64().map(|x| x / scale).ok_or_else(|| "réponse inattendue de BlockCypher".into())
        }
        "xrp" => {
            let v = post_json(http, "https://xrplcluster.com/", json!({ "method": "account_info", "params": [{ "account": address, "ledger_index": "validated" }] })).await?;
            if v["result"]["error"].as_str() == Some("actNotFound") {
                return Ok(0.0);
            }
            v["result"]["account_data"]["Balance"].as_str().and_then(|x| x.parse::<f64>().ok()).map(|x| x / scale).ok_or_else(|| "réponse inattendue du nœud XRP".into())
        }
        "tron" => {
            let v = get_json(http, &format!("https://api.trongrid.io/v1/accounts/{address}")).await?;
            let acc = &v["data"][0];
            if acc.is_null() {
                return Ok(0.0);
            }
            if contract.is_empty() {
                Ok(acc["balance"].as_f64().unwrap_or(0.0) / scale)
            } else {
                let raw = acc["trc20"].as_array().and_then(|l| l.iter().find_map(|m| m[contract].as_str().map(String::from))).unwrap_or_default();
                Ok(raw.parse::<f64>().unwrap_or(0.0) / scale)
            }
        }
        "atom" => {
            const LCD: &str = "https://cosmos-rest.publicnode.com/cosmos";
            if asset_id == "staked" {
                let v = get_json(http, &format!("{LCD}/staking/v1beta1/delegations/{address}")).await?;
                let sum: f64 = v["delegation_responses"].as_array().map(|l| l.iter().filter_map(|d| d["balance"]["amount"].as_str()?.parse::<f64>().ok()).sum()).unwrap_or(0.0);
                Ok(sum / scale)
            } else {
                let v = get_json(http, &format!("{LCD}/bank/v1beta1/balances/{address}/by_denom?denom=uatom")).await?;
                Ok(v["balance"]["amount"].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) / scale)
            }
        }
        "ada" => ada_balance(http, address).await,
        "xlm" => {
            let r = http.get(format!("https://horizon.stellar.org/accounts/{address}")).send().await.map_err(|_| "Stellar injoignable".to_string())?;
            if r.status() == reqwest::StatusCode::NOT_FOUND {
                return Ok(0.0);
            }
            let v: Value = r.json().await.map_err(|_| "réponse illisible de Stellar".to_string())?;
            let b = v["balances"].as_array().and_then(|l| l.iter().find(|b| b["asset_type"] == "native")).and_then(|b| b["balance"].as_str()?.parse::<f64>().ok());
            Ok(b.unwrap_or(0.0))
        }
        "ton" => {
            let v = get_json(http, &format!("https://toncenter.com/api/v2/getAddressBalance?address={address}")).await?;
            let raw = v["result"].as_str().map(String::from).or_else(|| v["result"].as_i64().map(|x| x.to_string())).ok_or("réponse inattendue de Toncenter")?;
            Ok(raw.parse::<f64>().unwrap_or(0.0) / scale)
        }
        "sui" => {
            const SUI: &str = "https://fullnode.mainnet.sui.io";
            if asset_id == "staked" {
                let v = post_json(http, SUI, json!({ "jsonrpc": "2.0", "id": 1, "method": "suix_getStakes", "params": [address] })).await?;
                let mut sum = 0.0;
                for d in v["result"].as_array().into_iter().flatten() {
                    for st in d["stakes"].as_array().into_iter().flatten() {
                        let p = |k: &str| st[k].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
                        sum += p("principal") + p("estimatedReward");
                    }
                }
                Ok(sum / scale)
            } else {
                let v = post_json(http, SUI, json!({ "jsonrpc": "2.0", "id": 1, "method": "suix_getBalance", "params": [address, "0x2::sui::SUI"] })).await?;
                v["result"]["totalBalance"].as_str().and_then(|x| x.parse::<f64>().ok()).map(|x| x / scale).ok_or_else(|| "réponse inattendue du nœud Sui".into())
            }
        }
        "aptos" => {
            let r = http.get(format!("https://api.mainnet.aptoslabs.com/v1/accounts/{address}/balance/0x1::aptos_coin::AptosCoin")).send().await.map_err(|_| "Aptos injoignable".to_string())?;
            if r.status() == reqwest::StatusCode::NOT_FOUND {
                return Ok(0.0);
            }
            let txt = r.text().await.map_err(|_| "réponse illisible d'Aptos".to_string())?;
            Ok(txt.trim().trim_matches('"').parse::<f64>().map_err(|_| "réponse inattendue d'Aptos".to_string())? / scale)
        }
        "dot" => {
            // depuis la migration de 2025, les DOT vivent sur l'Asset Hub ; l'ancienne chaîne est ajoutée par sécurité
            let mut total = 0.0;
            let mut ok = false;
            for host in ["polkadot-asset-hub-public-sidecar", "polkadot-public-sidecar"] {
                if let Ok(v) = get_json(http, &format!("https://{host}.parity-chains.parity.io/accounts/{address}/balance-info")).await {
                    let n = |k: &str| v[k].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
                    total += n("free") + n("reserved");
                    ok = true;
                }
            }
            if ok { Ok(total / scale) } else { Err("nœuds Polkadot injoignables".into()) }
        }
        "near" if asset_id == "staked" => near_staked(http, address).await,
        "near" => near_liquid(http, address).await,
        _ => Err("réseau non pris en charge".into()),
    }
}

/// Bittensor : (libre, staké, total) en TAO.
async fn tao_account(http: &reqwest::Client, address: &str, tao_key: &str) -> Result<(f64, f64, f64), String> {
    if tao_key.is_empty() {
        return Err("clé Taostats manquante".into());
    }
    // nouvelle API Taostats (l'ancienne /api/… est coupée depuis novembre 2026)
    let url = format!("https://api.taostats.io/v1/accounts/{address}");
    let r = http.get(url).header("Authorization", tao_key).send().await.map_err(|e| e.without_url().to_string())?;
    if r.status() == 401 || r.status() == 403 {
        return Err("clé Taostats refusée".into());
    }
    if r.status() == 404 {
        return Ok((0.0, 0.0, 0.0)); // adresse jamais utilisée
    }
    if !r.status().is_success() {
        return Err(format!("Taostats a répondu {}", r.status()));
    }
    let v: Value = r.json().await.map_err(|e| e.without_url().to_string())?;
    tao_parse(&v)
}

/// Lit la réponse Taostats, qu'elle arrive en `{data:{…}}`, `{data:[{…}]}` ou à plat. Montants en RAO (1 TAO = 10⁹ RAO).
fn tao_parse(v: &Value) -> Result<(f64, f64, f64), String> {
    let row = match &v["data"] {
        Value::Array(a) => match a.first() {
            Some(r) => r,
            None => return Ok((0.0, 0.0, 0.0)),
        },
        Value::Object(_) => &v["data"],
        _ => v,
    };
    let num = |k: &str| row[k].as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| row[k].as_f64());
    let free = num("balance_free").map(|x| x / 1e9);
    let staked = num("balance_staked").map(|x| x / 1e9);
    let total = match (num("balance_total"), free, staked) {
        (Some(t), _, _) => t / 1e9,
        (None, Some(f), Some(s)) => f + s,
        (None, Some(f), None) => f,
        _ => return Err("réponse inattendue de Taostats".into()),
    };
    Ok((free.unwrap_or(f64::NAN), staked.unwrap_or(f64::NAN), total))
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

async fn get_json(http: &reqwest::Client, url: &str) -> Result<Value, String> {
    let host = url.split('/').nth(2).unwrap_or("service").to_string();
    let r = http.get(url).send().await.map_err(|_| format!("{host} injoignable"))?;
    if !r.status().is_success() {
        return Err(format!("{host} : erreur {}", r.status().as_u16()));
    }
    r.json().await.map_err(|_| format!("réponse illisible de {host}"))
}

/// Cardano : tout le compte (toutes les adresses + récompenses), via l'adresse de staking, par Koios.
async fn ada_balance(http: &reqwest::Client, address: &str) -> Result<f64, String> {
    const KOIOS: &str = "https://api.koios.rest/api/v1";
    let stake = if address.starts_with("stake1") {
        address.to_string()
    } else {
        let v = post_json(http, &format!("{KOIOS}/address_info"), json!({ "_addresses": [address] })).await?;
        match v[0]["stake_address"].as_str() {
            Some(s) => s.to_string(),
            None => return Ok(v[0]["balance"].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) / 1e6),
        }
    };
    let v = post_json(http, &format!("{KOIOS}/account_info"), json!({ "_stake_addresses": [stake] })).await?;
    Ok(v[0]["total_balance"].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) / 1e6)
}

const NEAR_RPC: &[&str] = &["https://rpc.mainnet.fastnear.com", "https://rpc.mainnet.near.org"];

/// Appel au nœud NEAR (deux nœuds publics, le second en secours).
async fn near_rpc(http: &reqwest::Client, params: Value) -> Result<Value, String> {
    let mut last = String::from("nœud NEAR injoignable");
    for url in NEAR_RPC {
        match post_json(http, url, json!({ "jsonrpc": "2.0", "id": 1, "method": "query", "params": params })).await {
            Ok(v) if v.get("error").is_none() && v["result"].get("error").is_none() => return Ok(v["result"].clone()),
            Ok(v) => {
                let msg = v["error"]["cause"]["name"].as_str().or(v["result"]["error"].as_str()).unwrap_or("erreur").to_string();
                if msg.contains("UNKNOWN_ACCOUNT") || msg.contains("does not exist") {
                    return Err("compte NEAR inconnu (jamais utilisé)".into());
                }
                last = format!("nœud NEAR : {msg}");
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn yocto(s: &str) -> f64 {
    s.trim_matches('"').parse::<f64>().unwrap_or(0.0) / 1e24
}

/// NEAR disponibles sur le compte (hors staking chez les validateurs).
async fn near_liquid(http: &reqwest::Client, account: &str) -> Result<f64, String> {
    let r = near_rpc(http, json!({ "request_type": "view_account", "finality": "final", "account_id": account })).await?;
    let amount = r["amount"].as_str().ok_or("réponse inattendue du nœud NEAR")?;
    Ok(yocto(amount) + r["locked"].as_str().map(yocto).unwrap_or(0.0))
}

/// NEAR délégués à des validateurs (Ledger Live, MyNearWallet…) : liste des pools via FastNear,
/// puis le solde total (staké + en cours de retrait) demandé à chaque pool.
async fn near_staked(http: &reqwest::Client, account: &str) -> Result<f64, String> {
    let url = format!("https://api.fastnear.com/v1/account/{account}/staking");
    let v: Value = http.get(&url).send().await.map_err(|_| "liste des validateurs injoignable".to_string())?.json().await.map_err(|_| "liste des validateurs illisible".to_string())?;
    let pools: Vec<String> = v["pools"].as_array().map(|a| a.iter().filter_map(|p| p["pool_id"].as_str().or(p.as_str()).map(String::from)).collect()).unwrap_or_default();
    let args = base64_std(json!({ "account_id": account }).to_string().as_bytes());
    let mut total = 0.0;
    for pool in pools.iter().take(20) {
        let r = near_rpc(http, json!({ "request_type": "call_function", "finality": "final", "account_id": pool, "method_name": "get_account_total_balance", "args_base64": args })).await?;
        let bytes: Vec<u8> = r["result"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u8)).collect()).unwrap_or_default();
        total += yocto(&String::from_utf8_lossy(&bytes));
    }
    Ok(total)
}

fn base64_std(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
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
        c if is_evm(c) => {
            let rpc = evm_rpc(c).unwrap_or_default();
            let list: Vec<_> = ASSETS.iter().filter(|a| a.0 == chain).collect();
            let addr = address.trim_start_matches("0x").to_lowercase();
            let reqs: Vec<Value> = list
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    if a.2.is_empty() {
                        json!({ "jsonrpc": "2.0", "id": i, "method": "eth_getBalance", "params": [address, "latest"] })
                    } else {
                        json!({ "jsonrpc": "2.0", "id": i, "method": "eth_call", "params": [{ "to": a.2, "data": format!("{}{addr:0>64}", evm_selector(a.1)) }, "latest"] })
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
                // sur les réseaux secondaires, une ligne à zéro n'apporte rien
                if (a.1 == "native" && matches!(chain, "eth" | "bsc")) || q > 0.0 {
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
        "dot" | "ltc" | "doge" | "xrp" | "tron" | "atom" | "ada" | "xlm" | "ton" | "sui" | "aptos" => {
            let mut out = Vec::new();
            for a in ASSETS.iter().filter(|a| a.0 == chain) {
                match balance(http, chain, address, a.1, "").await {
                    Ok(q) if a.1 == "native" || q > 0.0 => out.push(found(chain, a.1, a.4, q, "")),
                    Ok(_) => {}
                    Err(e) if a.1 == "native" => return Err(e),
                    Err(e) => out.push(found(chain, "", a.4, f64::NAN, &e)),
                }
            }
            Ok(out)
        }
        "near" => {
            let mut out = vec![found("near", "native", "NEAR", near_liquid(http, address).await?, "")];
            match near_staked(http, address).await {
                Ok(s) if s > 0.0 => out.push(found("near", "staked", "NEAR stakés", s, "")),
                Ok(_) => {}
                Err(e) => out.push(found("near", "", "NEAR stakés", f64::NAN, &e)),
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
        assert!(valid_address("near", "462a3aa773e6b6242dec43cf0ef183892d56be04d27ce514b41fa462f41b98c3"));
        assert!(valid_address("near", "alice.near"));
        assert_eq!(detect("462a3aa773e6b6242dec43cf0ef183892d56be04d27ce514b41fa462f41b98c3"), vec!["near"]);
        assert_eq!(detect("0x00000000219ab540356cBB839Cbe05303d7705Fa").len(), EVM.len());
        assert_eq!(detect("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq"), vec!["btc"]);
        assert_eq!(detect("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"), vec!["btc"]);
        assert_eq!(detect("LM2WMpR1Rp6j3Sa59cMXMs1SPzj9eXpGc1"), vec!["ltc"]);
        assert_eq!(detect("DH5yaieqoZN36fDVciNyRueRGvGLR3mr7L"), vec!["doge"]);
        assert_eq!(detect("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"), vec!["tron"]);
        assert_eq!(detect("rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh"), vec!["xrp"]);
        assert_eq!(detect("cosmos1hsk6jryyqjfhp5dhc55tc9jtckygx0eph6dd02"), vec!["atom"]);
        assert_eq!(detect("GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7"), vec!["xlm"]);
        assert_eq!(detect("EQCD39VS5jcptHL8vMjEXrzGaRcCVYto7HUn4bpAOg8xqB2N"), vec!["ton"]);
        assert_eq!(detect("0x0000000000000000000000000000000000000000000000000000000000000005"), vec!["sui", "aptos"]);
        assert_eq!(detect("So11111111111111111111111111111111111111112"), vec!["sol"]);
        assert_eq!(detect("5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY"), vec!["tao"]);
        assert_eq!(detect("13UVJyLnbVp9RBZYFwFGyDvVd1y27Tt8tkntv6Q7JVPhFsTB"), vec!["dot"]);
        let one = serde_json::json!({ "data": { "balance_free": "1500000000", "balance_staked": "2000000000", "balance_total": "3500000000" } });
        assert_eq!(tao_parse(&one), Ok((1.5, 2.0, 3.5)));
        let list = serde_json::json!({ "data": [{ "balance_free": "1000000000", "balance_staked": "1000000000" }] });
        assert_eq!(tao_parse(&list), Ok((1.0, 1.0, 2.0)));
        assert_eq!(tao_parse(&serde_json::json!({ "data": [] })), Ok((0.0, 0.0, 0.0)));
        assert!(!valid_address("near", "462A3AA773E6B6242DEC43CF0EF183892D56BE04D27CE514B41FA462F41B98C3"));
        assert_eq!(base64_std(b"{\"a\":1}"), "eyJhIjoxfQ==");
        assert_eq!(ticker("eth", "STETH"), "ETH");
        assert_eq!(ticker("eth", "LCETH"), "ETH");
        assert_eq!(ticker("bsc", "BTCB"), "BTC");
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
