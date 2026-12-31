use crate::components::brand::BrandChooser;
use crate::components::delta::Delta;
use crate::components::nav::SiteNav;
use crate::components::notyet::value_or_notyet;
use crate::data::*;
use crate::numeraires::{fmt_cap, fmt_value, price_parts, Numeraire};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

fn region_color(region: &str) -> &'static str {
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
fn MemberGrid(title: String, members: Vec<Country>, region_cap: f64) -> impl IntoView {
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

#[component]
pub fn CountryPage() -> impl IntoView {
    let numeraire = use_context::<RwSignal<Numeraire>>().expect("numeraire context");
    let params = leptos_router::hooks::use_params_map();

    // Legacy /state/jp → /state/japan (codes still resolve, then rewrite).
    Effect::new(move |_| {
        let p = params.get();
        let raw = p.get("slug").or_else(|| p.get("code")).unwrap_or_default();
        if raw.is_empty() {
            return;
        }
        if let Some(c) = find_country(&raw) {
            if raw.to_lowercase() != c.slug {
                crate::pages::map::navigate_client(&c.path());
            } else {
                document().set_title(&format!(
                    "{} — capital, freedom & openness | Cyberstates",
                    c.name
                ));
            }
        }
    });

    let country = move || {
        let p = params.get();
        let raw = p.get("slug").or_else(|| p.get("code")).unwrap_or_default();
        find_country(&raw)
    };

    view! {
        <div class="page-frame">
            {move || match country() {
                None => view! {
                    <div>
                        <SiteHeader />
                        <h1 style="color: var(--cyber-red); margin-top: 40px;">"STATE NOT FOUND"</h1>
                    </div>
                }.into_any(),
                Some(c) => {
                    let idx = c.index();
                    let sc = |v: f64| -> &'static str {
                        if v > 60.0 { "var(--cyber-green)" }
                        else if v > 40.0 { "var(--cyber-cyan)" }
                        else if v > 25.0 { "var(--cyber-yellow)" }
                        else if v > 10.0 { "var(--cyber-orange)" }
                        else { "var(--cyber-red)" }
                    };
                    let freedom_color = sc(idx.freedom);
                    let openness_color = sc(idx.openness);

                    let home_color = region_color(&c.region);

                    let flag = c.flag.clone();
                    let name = c.name.clone();
                    let code_str = c.code.clone();
                    let region = c.region.clone();
                    let pop = c.population_fmt();
                    let area = c.land_area_fmt();
                    let token_code = c.currency_code.clone();
                    let token_slug = token_code.to_lowercase();
                    let token_name = c.currency_name.clone();
                    let supply = c.supply_fmt();
                    // the card follows the global numeraire, exactly like the
                    // table — capital and derived values reprice on the chooser
                    let cap_b = c.money_supply_b_usd;
                    let price_usd = c.token_price_usd;
                    let cap_delta = c.cap_delta();
                    let price_delta = c.price_delta();
                    let human_usd = c.metric(SortField::Human);
                    let land_usd = c.metric(SortField::Land);

                    // rank in each rating = position in that landing's table
                    let all_states = load_countries();

                    // an aggregate lists its member states, richest first,
                    // so the page shows what the sum is made of
                    let mut members: Vec<Country> = if is_aggregate(&c.code) {
                        all_states.iter()
                            .filter(|o| !is_aggregate(&o.code))
                            .filter_map(|o| o.part_in(&c.region))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    members.sort_by(|a, b| b.money_supply_b_usd.partial_cmp(&a.money_supply_b_usd).unwrap_or(std::cmp::Ordering::Equal));
                    let member_count = members.len();
                    // whole states first, then the mainland states with a share
                    let (at_home, holders): (Vec<Country>, Vec<Country>) = members
                        .into_iter()
                        .partition(|m| all_states.iter().any(|o| o.code == m.code && o.region == m.region));
                    let region_cap = c.money_supply_b_usd;
                    // a state on several grounds shows what it holds on each
                    let grounds = if c.shares.is_empty() { Vec::new() } else { c.parts() };
                    let rank_of = |f: SortField| -> (String, &'static str, &'static str) {
                        let mine = c.metric(f);
                        let rank = all_states.iter().filter(|o| o.metric(f) > mine).count() + 1;
                        // podium badges wear their metal at full brightness
                        match rank_medal(rank) {
                            Some(m) => (format!("#{}", rank), m, "1"),
                            None => (format!("#{}", rank), "var(--cyber-green)", "0.75"),
                        }
                    };
                    let r_capital = rank_of(SortField::Capital);
                    let r_human = rank_of(SortField::Human);
                    let r_land = rank_of(SortField::Land);
                    let r_freedom = rank_of(SortField::Freedom);
                    let r_hosp = rank_of(SortField::Hospitality);
                    let r_pop = rank_of(SortField::Population);
                    let r_area = rank_of(SortField::Territory);
                    let r_density = rank_of(SortField::Density);
                    let freedom_str = format!("{:.1}", idx.freedom);
                    let freedom_bar = format!("{}%", idx.freedom.min(100.0));
                    let openness_str = format!("{:.1}", idx.openness);
                    let openness_bar = format!("{}%", idx.openness.min(100.0));
                    let density = if c.land_area_km2 > 0 {
                        format!("{:.1}/km²", c.population as f64 / c.land_area_km2 as f64)
                    } else {
                        "N/A".to_string()
                    };

                    // Index
                    let idx = c.index();
                    let eco_out = format!("{:.1}%", idx.eco_out_pct);
                    let eco_in = format!("{:.1}%", idx.eco_in_pct);
                    let pop_out = format!("{:.1}%", idx.pop_out_pct);
                    let pop_in = format!("{:.1}%", idx.pop_in_pct);

                    // Get visa data
                    let outgoing = get_visa_outgoing(&c.code);
                    let incoming = get_visa_incoming(&c.name);

                    view! {
                        <div>
                            <SiteHeader />

                            // Hero: identity left, the two scores right
                            <div class="state-hero">
                                <div class="state-identity">
                                    <div style="display: flex; align-items: center; gap: 20px;">
                                        <span style="font-size: clamp(48px, 8vw, 72px); line-height: 1;">{flag}</span>
                                        <div>
                                            <h1 style="font-size: clamp(28px, 5vw, 52px); font-weight: 700; color: #fff; margin: 0; line-height: 1.05;">
                                                {name}
                                            </h1>
                                            <div style="display: flex; gap: 12px; align-items: center; margin-top: 10px;">
                                                <span style="font-size: 13px; color: #555; letter-spacing: 3px;">{code_str}</span>
                                                <span style:color=home_color style="font-size: 11px; padding: 3px 10px; border-radius: 2px; border: 1px solid; letter-spacing: 1px;">{region}</span>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            </div>

                            // Fundamental: measured, not computed
                            <div class="section-label" style="margin-top: 28px;">"FUNDAMENTAL"</div>
                            <div class="stat-grid">
                                <div class="stat-card">
                                    <div class="stat-label">"TOKEN"</div>
                                    <div class="stat-value" style="color: var(--cyber-yellow);">
                                        <a href=format!("/token/{}", token_slug) style="color: var(--cyber-yellow); text-decoration: none;">{token_code}</a>
                                    </div>
                                    <div style="font-size: 12px; color: #444; margin-top: 4px;">{token_name}</div>
                                </div>
                                <div class="stat-card">
                                    <div class="stat-label">"PRICE"<Delta pct=price_delta /></div>
                                    <div class="stat-value tabular-nums" style="color: var(--cyber-orange);">
                                        {move || {
                                            let (head, frac, unit) = price_parts(price_usd, numeraire.get());
                                            if head == "N/A" {
                                                view! { <crate::components::notyet::NotYet /> }.into_any()
                                            } else {
                                                view! {
                                                    <span>{head}</span>
                                                    <span class="price-frac">{frac}</span>
                                                    <span class="price-unit">{unit}</span>
                                                }.into_any()
                                            }
                                        }}
                                    </div>
                                </div>
                                <div class="stat-card">
                                    <div class="stat-label">"SUPPLY"</div>
                                    <div class="stat-value" style="color: #888;">{value_or_notyet(supply)}</div>
                                    <div style="font-size: 10px; color: #333; margin-top: 4px;">"native tokens in circulation"</div>
                                </div>
                                <div class="stat-card">
                                    <div class="stat-label">"CAPITAL"<span class="rank-badge" style:color=r_capital.1 style:opacity=r_capital.2>{r_capital.0}</span><Delta pct=cap_delta /></div>
                                    <div class="stat-value" style="color: var(--cyber-yellow);">
                                        {move || value_or_notyet(fmt_cap(cap_b, numeraire.get()))}
                                    </div>
                                    <div style="font-size: 10px; color: #333; margin-top: 4px;">"money supply"</div>
                                </div>
                                <div class="stat-card">
                                    <div class="stat-label">"POPULATION"<span class="rank-badge" style:color=r_pop.1 style:opacity=r_pop.2>{r_pop.0}</span></div>
                                    <div class="stat-value">{pop}</div>
                                </div>
                                <div class="stat-card">
                                    <div class="stat-label">"TERRITORY"<span class="rank-badge" style:color=r_area.1 style:opacity=r_area.2>{r_area.0}</span></div>
                                    <div class="stat-value" style="color: var(--cyber-blue);">{area}</div>
                                </div>
                            </div>

                            // Derived: computed from the fundamentals
                            <div class="section-label" style="margin-top: 20px;">"DERIVED"</div>
                            <div class="stat-grid">
                                <div class="stat-card">
                                    <div class="stat-label">"CITIZEN VALUE"<span class="rank-badge" style:color=r_human.1 style:opacity=r_human.2>{r_human.0}</span></div>
                                    <div class="stat-value" style="color: var(--cyber-green);">
                                        {move || value_or_notyet(fmt_value(human_usd, numeraire.get()))}
                                    </div>
                                    <div style="font-size: 10px; color: #333; margin-top: 4px;">"capital per person"</div>
                                </div>
                                <div class="stat-card">
                                    <div class="stat-label">"LAND VALUE"<span class="rank-badge" style:color=r_land.1 style:opacity=r_land.2>{r_land.0}</span></div>
                                    <div class="stat-value" style="color: var(--cyber-cyan);">
                                        {move || value_or_notyet(fmt_value(land_usd, numeraire.get()))}
                                    </div>
                                    <div style="font-size: 10px; color: #333; margin-top: 4px;">"capital per km²"</div>
                                </div>
                                <div class="stat-card">
                                    <div class="stat-label">"DENSITY"<span class="rank-badge" style:color=r_density.1 style:opacity=r_density.2>{r_density.0}</span></div>
                                    <div class="stat-value" style="color: var(--cyber-purple);">{density}</div>
                                    <div style="font-size: 10px; color: #333; margin-top: 4px;">"population per km²"</div>
                                </div>
                            </div>

                            // the two visa-matrix scores: value, bar, and the
                            // formula with its live components
                            <div class="score-grid" style="margin-top: 12px;">
                                <div class="stat-card">
                                    <div class="stat-label">"TRAVEL FREEDOM"<span class="rank-badge" style:color=r_freedom.1 style:opacity=r_freedom.2>{r_freedom.0}</span></div>
                                    <div class="stat-value tabular-nums" style:color=freedom_color>{freedom_str}</div>
                                    <div style="height: 5px; background: #111; border-radius: 3px; overflow: hidden; margin-top: 8px;">
                                        <div class="openness-bar" style:width=freedom_bar style:background=freedom_color></div>
                                    </div>
                                    <div style="font-size: 11px; color: #444; margin-top: 8px;">
                                        "√( eco out "<span style="color: var(--cyber-green);">{eco_out}</span>" × pop out "<span style="color: var(--cyber-cyan);">{pop_out}</span>" )  — of world reachable"
                                    </div>
                                </div>
                                <div class="stat-card">
                                    <div class="stat-label">"HOSPITALITY"<span class="rank-badge" style:color=r_hosp.1 style:opacity=r_hosp.2>{r_hosp.0}</span></div>
                                    <div class="stat-value tabular-nums" style:color=openness_color>{openness_str}</div>
                                    <div style="height: 5px; background: #111; border-radius: 3px; overflow: hidden; margin-top: 8px;">
                                        <div class="openness-bar" style:width=openness_bar style:background=openness_color></div>
                                    </div>
                                    <div style="font-size: 11px; color: #444; margin-top: 8px;">
                                        "√( eco in "<span style="color: var(--cyber-magenta);">{eco_in}</span>" × pop in "<span style="color: var(--cyber-pink);">{pop_in}</span>" )  — of world admitted"
                                    </div>
                                </div>
                            </div>

                            // the ground of a state that stands in several regions
                            {(!grounds.is_empty()).then(|| view! {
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
                            })}

                            // A georegion is the ground in it: the states at home
                            // there, then the mainland states that hold a share
                            {(member_count > 0).then(|| view! {
                                <MemberGrid
                                    title=format!("{} MEMBER STATES", at_home.len())
                                    members=at_home
                                    region_cap=region_cap
                                />
                                {(!holders.is_empty()).then(|| view! {
                                    <MemberGrid
                                        title=format!("{} STATES HOLD A SHARE", holders.len())
                                        members=holders
                                        region_cap=region_cap
                                    />
                                })}
                            })}

                            // Visa sections side by side (single states only)
                            {(member_count == 0).then(|| view! {
                            <div class="visa-grid" style="margin-top: 40px;">
                                <FilterableVisaSection
                                    title="OUTGOING — WHERE CITIZENS CAN TRAVEL"
                                    title_color="var(--cyber-green)"
                                    entries=outgoing
                                />
                                <FilterableVisaSection
                                    title="INCOMING — WHO CAN VISIT"
                                    title_color="var(--cyber-magenta)"
                                    entries=incoming
                                />
                            </div>
                            })}
                        </div>
                    }.into_any()
                }
            }}
        </div>
    }
}

/// Standard site shell header for drill-down pages: logo + suffix, search
/// that jumps to the states table on Enter, and the constant nav.
#[component]
pub fn SiteHeader() -> impl IntoView {
    view! {
        <div class="site-chrome">
        <div class="header-row1">
            <div class="logo-zone">
                <BrandChooser />
                <div class="logo-suffix"></div>
            </div>
            <SiteNav active="" />
        </div>
        </div>
        <div class="search-dock">
            <input
                type="text"
                class="search-input"
                placeholder="Search country, code, or currency..."
                on:keydown=move |ev| {
                    if ev.key() == "Enter" {
                        let target = ev.target().unwrap();
                        let input: web_sys::HtmlInputElement = target.unchecked_into();
                        crate::pages::map::navigate_client(&format!("/?q={}", input.value()));
                    }
                }
            />
                        <a href="https://x.com/cyberiacap" target="_blank" rel="noopener" class="dock-credit">
                    "🏴 a "<span style="color: var(--cyber-green);">"cyberia"</span>" project"
                </a>
        </div>
    }
}

#[component]
fn FilterableVisaSection(
    title: &'static str,
    title_color: &'static str,
    entries: Vec<VisaAccess>,
) -> impl IntoView {
    let (filter, set_filter) = signal(String::new()); // "" = all

    // Merged categories: eta + e-visa = "online"
    let categories: &[(&str, &[&str])] = &[
        ("visa-free", &["visa-free"]),
        ("visa-on-arrival", &["visa-on-arrival"]),
        ("online", &["eta", "e-visa"]),
        ("visa-required", &["visa-required"]),
        ("no-admission", &["no-admission"]),
    ];
    let counts: Vec<(String, usize)> = categories
        .iter()
        .filter_map(|(key, types)| {
            let n = entries
                .iter()
                .filter(|e| types.contains(&e.access_type.as_str()))
                .count();
            if n > 0 {
                Some((key.to_string(), n))
            } else {
                None
            }
        })
        .collect();

    let all_countries = load_countries();

    // Pre-compute hrefs
    let entries_with_href: Vec<(VisaAccess, Option<String>)> = entries
        .into_iter()
        .map(|e| {
            let href = all_countries
                .iter()
                .find(|c| c.name == e.country)
                .map(|c| c.path());
            (e, href)
        })
        .collect();

    view! {
        <div>
            <div style:color=title_color style="font-size: 11px; letter-spacing: 3px; margin-bottom: 16px;">
                {title}
            </div>

            // Filter badges
            <div style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px;">
                {counts.into_iter().map(|(t, n)| {
                    let t_for_click = t.clone();
                    let t_c1 = t.clone();
                    let t_c2 = t.clone();
                    let t_c3 = t.clone();
                    let color = access_type_color(if t == "online" { "e-visa" } else { &t });
                    let label = access_type_label(if t == "online" { "e-visa" } else { &t });
                    let text = format!("{} {}", n, label);
                    view! {
                        <button
                            style:color=move || if filter.get().is_empty() || filter.get() == t_c1 { color } else { "#333" }
                            style:border-color=move || if filter.get() == t_c2 { color } else { "currentColor" }
                            style:background=move || if filter.get() == t_c3 { "rgba(255,255,255,0.05)" } else { "transparent" }
                            style="font-size: 11px; padding: 3px 8px; border: 1px solid; border-radius: 2px; letter-spacing: 1px; cursor: pointer; font-family: 'Play', sans-serif;"
                            on:click=move |_| {
                                if filter.get() == t_for_click {
                                    set_filter.set(String::new()); // toggle off
                                } else {
                                    set_filter.set(t_for_click.clone());
                                }
                            }
                        >
                            {text}
                        </button>
                    }
                }).collect::<Vec<_>>()}
            </div>

            // Table
            <div style="border: 1px solid #111; border-radius: 4px; max-height: 600px; overflow-y: auto;">
                <table class="cyber-table" style="font-size: 12px;">
                    <thead>
                        <tr>
                            <th style="padding: 8px 12px;">"STATE"</th>
                            <th style="padding: 8px 12px;">"ACCESS"</th>
                            <th style="padding: 8px 12px; text-align: right;">"DAYS"</th>
                        </tr>
                    </thead>
                    <tbody>
                        {move || {
                            let f = filter.get();
                            entries_with_href.iter()
                                .filter(|(e, _)| {
                                    if f.is_empty() { return true; }
                                    if f == "online" {
                                        e.access_type == "eta" || e.access_type == "e-visa"
                                    } else {
                                        e.access_type == f
                                    }
                                })
                                .map(|(e, href)| {
                                    let color = access_type_color(&e.access_type);
                                    let label = access_type_label(&e.access_type).to_string();
                                    let country = e.country.clone();
                                    let days_str = e.days.map(|d| format!("{}", d)).unwrap_or_else(|| "—".to_string());
                                    let href = href.clone();

                                    view! {
                                        <tr style="cursor: default;">
                                            <td style="padding: 6px 12px;">
                                                {match href {
                                                    Some(h) => view! {
                                                        <a href=h style="color: #ccc; text-decoration: none;">{country}</a>
                                                    }.into_any(),
                                                    None => view! {
                                                        <span style="color: #888;">{country}</span>
                                                    }.into_any(),
                                                }}
                                            </td>
                                            <td style="padding: 6px 12px;">
                                                <span style:color=color style="font-size: 10px; letter-spacing: 1px;">{label}</span>
                                            </td>
                                            <td class="tabular-nums" style="padding: 6px 12px; text-align: right; color: #666;">
                                                {days_str}
                                            </td>
                                        </tr>
                                    }
                                })
                                .collect::<Vec<_>>()
                        }}
                    </tbody>
                </table>
            </div>
        </div>
    }
}
