//! The four georegions of Earth — the one place the division is written.
//!
//! The ground decides. The Americas, Eurasia and Africa are the mainlands;
//! Atlantis is the ocean with every island in it, Australia and Antarctica.
//! The Suez canal parts Eurasia from Africa and is Atlantis itself.
//!
//! A state with ground on a mainland is at home there (`region` in
//! states/*.toml) and holds a share in every other region it has ground in:
//! Malaysia is Eurasia and holds Borneo's north in Atlantis. The shares are
//! measured by scripts/georegion_shares.py into georegions/shares.toml.
//!
//! Shared by `build.rs`, the app and the prerender (`#[path]` include), so it
//! depends on nothing but std.

#![allow(dead_code)] // each includer uses its own part

/// (listing code, name). The name is what `region = "…"` says in states/*.toml.
pub const GEOREGIONS: &[(&str, &str)] = &[
    ("AMER", "Americas"),
    ("EURA", "Eurasia"),
    ("AFRI", "Africa"),
    ("ATLA", "Atlantis"),
];

/// Everything listed that is not a place on Earth's roll.
pub const SOLAR_SYSTEM: &str = "Solar System";

/// Earth quoted as one body: its people and capital are the four regions' sum.
pub const EARTH: &str = "ERTH";

/// Listing slugs, tokens and landings that were renamed or folded into a
/// georegion on 2026-12-31; their old addresses redirect.
pub const OLD_STATE_SLUGS: &[(&str, &str)] = &[
    ("oceania", "atlantis"),
    ("ocna", "atlantis"),
    ("america", "americas"),
];
pub const OLD_TOKENS: &[(&str, &str)] = &[("ocn", "atla")];
pub const OLD_REGION_SLUGS: &[(&str, &str)] = &[
    ("north-america", "americas"),
    ("latin-america", "americas"),
    ("asia", "eurasia"),
    ("europe", "eurasia"),
    ("middle-east", "eurasia"),
    ("terra-nullius", "africa"),
    ("oceania", "atlantis"),
    ("antarctica", "atlantis"),
];

pub fn renamed<'a>(table: &[(&'static str, &'static str)], key: &'a str) -> &'a str {
    table
        .iter()
        .find(|(old, _)| *old == key)
        .map(|(_, new)| *new)
        .unwrap_or(key)
}

/// The region a listing code sums over, if the code is a georegion.
pub fn region_of_aggregate(code: &str) -> Option<&'static str> {
    GEOREGIONS.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

/// The listing code of a region name.
pub fn aggregate_of_region(region: &str) -> Option<&'static str> {
    GEOREGIONS
        .iter()
        .find(|(_, n)| *n == region)
        .map(|(c, _)| *c)
}

pub fn is_aggregate(code: &str) -> bool {
    region_of_aggregate(code).is_some()
}

/// On Earth: the totals and the visa index sum over these states only, so
/// celestial listings never dilute the scores.
pub fn is_terrestrial(region: &str) -> bool {
    aggregate_of_region(region).is_some()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stocks {
    pub population: u64,
    pub land_area_km2: u64,
    pub capital_b: f64,
    pub capital_prev_b: f64,
}

/// What a state holds outside its home region: the fraction of its land and
/// of its people. Capital follows the people — money is held by them, and no
/// source counts it by island.
#[derive(Clone, Debug, PartialEq)]
pub struct Share {
    pub region: String,
    pub land: f64,
    pub people: f64,
}

impl Stocks {
    fn part(&self, land: f64, people: f64) -> Stocks {
        Stocks {
            population: (self.population as f64 * people).round() as u64,
            land_area_km2: (self.land_area_km2 as f64 * land).round() as u64,
            capital_b: self.capital_b * people,
            capital_prev_b: self.capital_prev_b * people,
        }
    }
}

/// A state's stocks by region: home first, with what the shares leave to it,
/// so the parts always add up to the state.
pub fn split_stocks(home: &str, whole: Stocks, shares: &[Share]) -> Vec<(String, Stocks)> {
    let mut rest = whole;
    let mut away = Vec::new();
    for s in shares {
        let part = whole.part(s.land, s.people);
        rest.population -= part.population;
        rest.land_area_km2 -= part.land_area_km2;
        rest.capital_b -= part.capital_b;
        rest.capital_prev_b -= part.capital_prev_b;
        away.push((s.region.clone(), part));
    }
    let mut out = vec![(home.to_string(), rest)];
    out.extend(away);
    out
}

/// A listing as it stands in `states/`: code, home region, stocks, shares.
pub type Listing<'a> = (&'a str, &'a str, Stocks, &'a [Share]);

/// The sum of every listing that is one, in the order given; None for a plain
/// state. The build and the prerender both take their numbers from here.
pub fn sums(listings: &[Listing]) -> Vec<Option<Stocks>> {
    let parts: Vec<(&str, String, Stocks)> = listings
        .iter()
        .flat_map(|(code, home, whole, shares)| {
            split_stocks(home, *whole, shares)
                .into_iter()
                .map(move |(region, s)| (*code, region, s))
        })
        .collect();
    listings
        .iter()
        .map(|(code, ..)| summed_stocks(code, parts.iter().map(|(c, r, s)| (*c, r.as_str(), *s))))
        .collect()
}

/// What a listing sums over: a georegion the ground in it, Earth all four.
/// `rows` is (code, region, stocks) of every part of every listing. None for a
/// plain state.
fn summed_stocks<'a>(
    code: &str,
    rows: impl Iterator<Item = (&'a str, &'a str, Stocks)>,
) -> Option<Stocks> {
    let own = region_of_aggregate(code);
    if own.is_none() && code != EARTH {
        return None;
    }
    let mut sum = Stocks::default();
    for (c, region, s) in rows {
        let member = match own {
            Some(name) => region == name,
            None => is_terrestrial(region),
        };
        if member && !is_aggregate(c) {
            sum.population += s.population;
            sum.land_area_km2 += s.land_area_km2;
            sum.capital_b += s.capital_b;
            sum.capital_prev_b += s.capital_prev_b;
        }
    }
    Some(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(population: u64) -> Stocks {
        Stocks {
            population,
            land_area_km2: population,
            capital_b: population as f64,
            capital_prev_b: population as f64,
        }
    }

    #[test]
    fn a_region_sums_its_members_and_earth_sums_all() {
        let rows = [
            ("ATLA", "Atlantis", s(999)),
            ("JP", "Atlantis", s(3)),
            ("AQ", "Atlantis", s(1)),
            ("CN", "Eurasia", s(10)),
            ("MARS", SOLAR_SYSTEM, s(500)),
        ];
        let sum = |code| summed_stocks(code, rows.iter().copied());
        assert_eq!(sum("ATLA"), Some(s(4)));
        assert_eq!(sum("EURA"), Some(s(10)));
        assert_eq!(sum(EARTH), Some(s(14)));
        assert_eq!(sum("JP"), None);
    }

    #[test]
    fn a_share_counts_in_the_region_it_lies_in() {
        let island = [Share {
            region: "Atlantis".into(),
            land: 0.5,
            people: 0.2,
        }];
        let of = sums(&[
            ("MY", "Eurasia", s(100), &island),
            ("ATLA", "Atlantis", Stocks::default(), &[]),
            ("EURA", "Eurasia", Stocks::default(), &[]),
            (EARTH, "Eurasia", Stocks::default(), &[]),
        ]);
        let people = |i: usize| of[i].map(|s| (s.population, s.land_area_km2));
        assert_eq!(people(0), None);
        assert_eq!(people(1), Some((20, 50)));
        assert_eq!(people(2), Some((80, 50)));
        assert_eq!(people(3), Some((100, 100)));
    }

    #[test]
    fn the_parts_of_a_state_add_up_to_it() {
        let whole = Stocks {
            population: 33_938_221,
            land_area_km2: 330_803,
            capital_b: 602.0,
            capital_prev_b: 600.0,
        };
        let share = Share {
            region: "Atlantis".into(),
            land: 0.6,
            people: 0.21,
        };
        let parts = split_stocks("Eurasia", whole, &[share]);
        assert_eq!(parts[0].0, "Eurasia");
        assert_eq!(parts[1].1.land_area_km2, 198_482);
        assert_eq!(
            parts.iter().map(|p| p.1.population).sum::<u64>(),
            whole.population
        );
        assert_eq!(
            parts.iter().map(|p| p.1.land_area_km2).sum::<u64>(),
            whole.land_area_km2
        );
        assert!((parts[0].1.capital_b + parts[1].1.capital_b - 602.0).abs() < 1e-9);
    }

    #[test]
    fn old_addresses_land_on_a_region() {
        for (_, new) in OLD_REGION_SLUGS {
            assert!(GEOREGIONS.iter().any(|(_, n)| n.to_lowercase() == *new));
        }
        assert_eq!(renamed(OLD_REGION_SLUGS, "europe"), "eurasia");
        assert_eq!(renamed(OLD_REGION_SLUGS, "africa"), "africa");
    }
}
