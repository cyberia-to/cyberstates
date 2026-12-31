use serde::Deserialize;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[path = "src/georegions.rs"]
mod georegions;
use georegions::{
    is_aggregate, is_terrestrial, split_stocks, summed_stocks, Share, Stocks, EARTH, SOLAR_SYSTEM,
};

#[derive(Deserialize)]
struct CountryToml {
    name: String,
    code: String,
    /// Canonical URL segment — authored in content, not invented here.
    slug: String,
    flag: String,
    region: String,
    /// Absent only where it is a sum (a georegion, Earth) — see `derive_sums`.
    population: Option<u64>,
    land_area_km2: Option<u64>,
    currency_code: String,
    currency_name: String,
    money_supply_b_usd: Option<f64>,
    #[serde(default)]
    token_price_usd: f64,
    /// Yesterday's snapshot, written by update-market-data before it
    /// overwrites the fields above — lets the UI show a day-over-day delta.
    #[serde(default)]
    money_supply_b_usd_prev: f64,
    #[serde(default)]
    token_price_usd_prev: f64,
    visa_free_destinations: u32,
    visa_free_inbound: u32,
    #[serde(default)]
    oceans: String,
    #[serde(default)]
    visa_access: Vec<VisaAccessToml>,
}

#[derive(Deserialize, Serialize)]
struct VisaAccessToml {
    country: String,
    #[serde(rename = "type")]
    access_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    days: Option<u32>,
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[derive(Deserialize)]
struct TokenToml {
    code: String,
    name: String,
    price_usd: f64,
    #[serde(default)]
    price_usd_prev: f64,
    total_supply_b_usd: f64,
    #[serde(default)]
    total_supply_b_usd_prev: f64,
}

#[derive(Deserialize)]
struct SharesToml {
    share: Vec<ShareToml>,
}

#[derive(Deserialize)]
struct ShareToml {
    code: String,
    region: String,
    land: f64,
    people: f64,
}

/// state code → what it holds outside its home region
fn load_shares(parsed: &[(String, CountryToml)]) -> HashMap<String, Vec<Share>> {
    let text = fs::read_to_string("georegions/shares.toml").expect("georegions/shares.toml");
    let file: SharesToml = toml::from_str(&text).expect("georegions/shares.toml");
    let mut out: HashMap<String, Vec<Share>> = HashMap::new();
    for s in file.share {
        let home = parsed
            .iter()
            .find(|(c, _)| *c == s.code)
            .map(|(_, c)| c.region.as_str());
        assert!(
            home.is_some_and(|h| h != s.region) && is_terrestrial(&s.region),
            "shares.toml: {} in {}: not a listed state, or its home",
            s.code,
            s.region
        );
        let shares = out.entry(s.code).or_default();
        shares.push(Share {
            region: s.region,
            land: s.land,
            people: s.people,
        });
        let sum = |f: fn(&Share) -> f64| shares.iter().map(f).sum::<f64>();
        assert!(
            sum(|s| s.land) < 1.0 && sum(|s| s.people) < 1.0,
            "shares.toml: more than the whole"
        );
    }
    out
}

impl CountryToml {
    fn stocks(&self) -> Stocks {
        Stocks {
            population: self.population.unwrap_or(0),
            land_area_km2: self.land_area_km2.unwrap_or(0),
            capital_b: self.money_supply_b_usd.unwrap_or(0.0),
            capital_prev_b: self.money_supply_b_usd_prev,
        }
    }
}

/// Hold every listing to the four georegions and fill in the sums: a region is
/// its member states, Earth is the four regions. A sum written by hand drifts
/// from its members, so it is not accepted in the file.
fn derive_sums(parsed: &mut [(String, CountryToml)], shares: &HashMap<String, Vec<Share>>) {
    for (_, c) in parsed.iter() {
        assert!(
            is_terrestrial(&c.region) || c.region == SOLAR_SYSTEM,
            "{}: region {:?} is not a georegion (src/georegions.rs)",
            c.code,
            c.region
        );
        let summed = is_aggregate(&c.code) || c.code == EARTH;
        let given = c.population.is_some() && c.money_supply_b_usd.is_some();
        let absent = c.population.is_none() && c.money_supply_b_usd.is_none();
        let land_ok = c.land_area_km2.is_some() != is_aggregate(&c.code);
        assert!(
            land_ok && if summed { absent } else { given },
            "{}: a state carries population, land and capital; a georegion and Earth carry no sums",
            c.code
        );
    }
    let mut parts: Vec<(String, String, Stocks)> = Vec::new();
    for (code, c) in parsed.iter() {
        let held = shares.get(code).map(Vec::as_slice).unwrap_or_default();
        for (region, stocks) in split_stocks(&c.region, c.stocks(), held) {
            parts.push((code.clone(), region, stocks));
        }
    }
    let sums: Vec<Option<Stocks>> = parsed
        .iter()
        .map(|(_, c)| {
            let rows = parts.iter().map(|(o, r, s)| (o.as_str(), r.as_str(), *s));
            summed_stocks(&c.code, rows)
        })
        .collect();
    for ((_, c), sum) in parsed.iter_mut().zip(sums) {
        if let Some(s) = sum {
            c.population = Some(s.population);
            // Earth keeps its own area: the whole surface, water included
            c.land_area_km2 = c.land_area_km2.or(Some(s.land_area_km2));
            c.money_supply_b_usd = Some(s.capital_b);
            c.money_supply_b_usd_prev = s.capital_prev_b;
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=src/georegions.rs");
    println!("cargo:rerun-if-changed=georegions/shares.toml");
    println!("cargo:rerun-if-changed=states");
    println!("cargo:rerun-if-changed=tokens");

    let states_dir = Path::new("states");
    if !states_dir.exists() {
        let out_dir = std::env::var("OUT_DIR").unwrap();
        fs::write(
            Path::new(&out_dir).join("countries.rs"),
            "pub fn load_countries() -> Vec<crate::data::Country> { vec![] }\n\
             pub fn load_standalone_tokens() -> Vec<crate::data::Token> { vec![] }\n\
             pub const VISA_DATA_JSON: &str = \"{}\";\n",
        )
        .unwrap();
        return;
    }

    let mut entries: Vec<_> = fs::read_dir(states_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map_or(false, |ext| ext == "toml"))
        .collect();
    entries.sort_by_key(|e| e.file_name());

    let mut code =
        String::from("pub fn load_countries() -> Vec<crate::data::Country> {\n    vec![\n");

    // We need to keep parsed data alive for references
    let mut parsed: Vec<(String, CountryToml)> = Vec::new();

    for entry in &entries {
        let content = fs::read_to_string(entry.path()).unwrap();
        let c: CountryToml = match toml::from_str(&content) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Warning: failed to parse {:?}: {}", entry.path(), e);
                continue;
            }
        };
        let code_key = c.code.clone();
        parsed.push((code_key, c));
    }

    let shares = load_shares(&parsed);
    derive_sums(&mut parsed, &shares);

    // Build visa JSON map: code -> [{ country, access_type, days }]
    let mut visa_json_map: HashMap<String, &Vec<VisaAccessToml>> = HashMap::new();
    let mut seen_slugs: HashMap<String, String> = HashMap::new();

    for (code_key, c) in &parsed {
        if !c.visa_access.is_empty() {
            visa_json_map.insert(code_key.clone(), &c.visa_access);
        }

        let slug = c.slug.trim().to_string();
        if slug.is_empty() {
            panic!(
                "empty slug for state {} — set slug = \"...\" in states/*.toml",
                c.code
            );
        }
        if !slug
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
        {
            panic!(
                "invalid slug {:?} for state {} — use [a-z0-9-]+ only",
                slug, c.code
            );
        }
        if let Some(other) = seen_slugs.insert(slug.clone(), c.code.clone()) {
            panic!(
                "slug collision {:?} for codes {} and {}",
                slug, other, c.code
            );
        }

        let held: String = shares
            .get(code_key)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|s| {
                format!(
                    "crate::georegions::Share {{ region: \"{}\".to_string(), land: {:.6}_f64, people: {:.6}_f64 }}, ",
                    s.region, s.land, s.people
                )
            })
            .collect();
        code.push_str(&format!(
            "        crate::data::Country {{\n\
             \x20           name: \"{}\".to_string(),\n\
             \x20           code: \"{}\".to_string(),\n\
             \x20           slug: \"{}\".to_string(),\n\
             \x20           flag: \"{}\".to_string(),\n\
             \x20           region: \"{}\".to_string(),\n\
             \x20           shares: vec![{}],\n\
             \x20           population: {},\n\
             \x20           land_area_km2: {},\n\
             \x20           currency_code: \"{}\".to_string(),\n\
             \x20           currency_name: \"{}\".to_string(),\n\
             \x20           money_supply_b_usd: {:.1},\n\
             \x20           token_price_usd: {:.6}_f64,\n\
             \x20           money_supply_b_usd_prev: {:.1},\n\
             \x20           token_price_usd_prev: {:.6}_f64,\n\
             \x20           visa_free_destinations: {},\n\
             \x20           visa_free_inbound: {},\n\
             \x20           oceans: \"{}\".to_string(),\n\
             \x20       }},\n",
            escape(&c.name),
            escape(&c.code),
            escape(&slug),
            escape(&c.flag),
            escape(&c.region),
            held,
            c.population.unwrap_or(0),
            c.land_area_km2.unwrap_or(0),
            escape(&c.currency_code),
            escape(&c.currency_name),
            c.money_supply_b_usd.unwrap_or(0.0),
            c.token_price_usd,
            c.money_supply_b_usd_prev,
            c.token_price_usd_prev,
            c.visa_free_destinations,
            c.visa_free_inbound,
            escape(&c.oceans),
        ));
    }

    code.push_str("    ]\n}\n\n");

    // Free-floating tokens (BTC, ETH, …) live in tokens/*.toml — no
    // member states yet. Merged at runtime by get_tokens().
    code.push_str("pub fn load_standalone_tokens() -> Vec<crate::data::Token> {\n    vec![\n");
    let tokens_dir = Path::new("tokens");
    if tokens_dir.exists() {
        let mut token_entries: Vec<_> = fs::read_dir(tokens_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().map_or(false, |ext| ext == "toml"))
            .collect();
        token_entries.sort_by_key(|e| e.file_name());
        for entry in &token_entries {
            let content = fs::read_to_string(entry.path()).unwrap();
            let t: TokenToml = match toml::from_str(&content) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("Warning: failed to parse {:?}: {}", entry.path(), e);
                    continue;
                }
            };
            let code_up = t.code.trim().to_uppercase();
            if code_up.is_empty() {
                panic!("empty code in {:?}", entry.path());
            }
            code.push_str(&format!(
                "        crate::data::Token {{\n\
                 \x20           code: \"{}\".to_string(),\n\
                 \x20           name: \"{}\".to_string(),\n\
                 \x20           price_usd: {:.6}_f64,\n\
                 \x20           price_usd_prev: {:.6}_f64,\n\
                 \x20           total_supply_b_usd: {:.4}_f64,\n\
                 \x20           total_supply_b_usd_prev: {:.4}_f64,\n\
                 \x20           total_population: 0,\n\
                 \x20           total_area_km2: 0,\n\
                 \x20           countries: vec![],\n\
                 \x20       }},\n",
                escape(&code_up),
                escape(&t.name),
                t.price_usd,
                t.price_usd_prev,
                t.total_supply_b_usd,
                t.total_supply_b_usd_prev,
            ));
        }
    }
    code.push_str("    ]\n}\n\n");

    // Serialize visa data as a single JSON string constant
    let visa_json = serde_json::to_string(&visa_json_map).unwrap_or_else(|_| "{}".to_string());
    let escaped_json = visa_json.replace('\\', "\\\\").replace('"', "\\\"");
    code.push_str(&format!(
        "pub const VISA_DATA_JSON: &str = \"{}\";\n",
        escaped_json
    ));

    let out_dir = std::env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out_dir).join("countries.rs"), code).unwrap();
}
