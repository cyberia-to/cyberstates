//! What a georegion is made of, as the pages show it.

use crate::components::notyet::value_or_notyet;
use crate::data::{aggregate_of_region, slug_for_code, Country};
use crate::numeraires::{fmt_cap, Numeraire};
use leptos::prelude::*;

pub fn region_color(region: &str) -> &'static str {
    match region {
        "Africa" => "var(--cyber-yellow)",
        "Eurasia" => "var(--cyber-purple)",
        "Americas" => "var(--cyber-cyan)",
        "Atlantis" => "var(--cyber-blue)",
        "Solar System" => "var(--cyber-red)",
        _ => "#666",
    }
}

/// States of a georegion, richest first, each with what it holds there and
/// its part of the region's capital.
#[component]
pub fn MemberGrid(title: String, members: Vec<Country>, region_cap: f64) -> impl IntoView {
    let numeraire = use_context::<RwSignal<Numeraire>>().expect("numeraire context");
    view! {
        <div style="margin-top: 32px;">
            <div class="section-label">{title}</div>
            <div class="pending-grid">
                {members.into_iter().map(|m| {
                    let pct = if region_cap > 0.0 { m.money_supply_b_usd / region_cap * 100.0 } else { 0.0 };
                    let cap = m.money_supply_b_usd;
                    let held = move || {
                        let cap = fmt_cap(cap, numeraire.get());
                        if pct >= 0.1 { format!("{cap} · {pct:.1}%") } else { cap }
                    };
                    view! {
                        <a href=m.path() class="region-pill pending-pill">
                            <span style="margin-right: 6px;">{m.flag.clone()}</span>
                            {m.name.clone()}
                            <span style="color: #555; margin-left: 6px; font-size: 11px;">{held}</span>
                        </a>
                    }
                }).collect_view()}
            </div>
        </div>
    }
}

/// The parts of a state that stands in several regions, one card each.
#[component]
pub fn GroundCards(grounds: Vec<Country>) -> impl IntoView {
    let numeraire = use_context::<RwSignal<Numeraire>>().expect("numeraire context");
    view! {
        <div class="section-label" style="margin-top: 20px;">"GROUND"</div>
        <div class="stat-grid">
            {grounds.into_iter().map(|g| {
                let cap = g.money_supply_b_usd;
                let href = aggregate_of_region(&g.region)
                    .and_then(slug_for_code)
                    .map(|s| format!("/state/{}", s))
                    .unwrap_or_default();
                let color = region_color(&g.region);
                view! {
                    <div class="stat-card">
                        <div class="stat-label">
                            <a href=href style:color=color style="text-decoration: none;">{g.region.to_uppercase()}</a>
                        </div>
                        <div class="stat-value" style="color: var(--cyber-yellow);">
                            {move || value_or_notyet(fmt_cap(cap, numeraire.get()))}
                        </div>
                        <div style="font-size: 12px; color: #666; margin-top: 4px;">
                            {format!("{} people · {}", g.population_fmt(), g.land_area_fmt())}
                        </div>
                    </div>
                }
            }).collect_view()}
        </div>
    }
}
