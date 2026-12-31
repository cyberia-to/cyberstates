use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

pub const WORLD_SVG: &str = include_str!("../../assets/world.svg");

/// The world with its fills already inlined: mounting this string shows
/// the map in final colors on its very first frame — switching pages
/// never flashes an unpainted world. Later changes patch the live DOM.
pub fn painted_world(values: &HashMap<String, f64>) -> String {
    let mut parts = WORLD_SVG.split("<path ");
    let mut out = String::with_capacity(WORLD_SVG.len() + values.len() * 48);
    out.push_str(parts.next().unwrap_or(""));
    for chunk in parts {
        let color = chunk
            .split("id=\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .and_then(|id| values.get(id))
            .map(|&v| value_to_color(v, 1.0))
            .unwrap_or_else(|| "#1a1a1a".to_string());
        out.push_str(&format!(
            "<path style=\"fill: {}; cursor: pointer;\" ",
            color
        ));
        out.push_str(chunk);
    }
    out
}

/// Cyber palette ramp: red → orange → yellow → cyan → green.
pub fn value_to_color(val: f64, max: f64) -> String {
    if max <= 0.0 {
        return "#111".to_string();
    }
    let t = (val / max).min(1.0).max(0.0);
    if t < 0.01 {
        return "#1a1a1a".to_string();
    }
    let (r, g, b) = if t < 0.25 {
        let s = t / 0.25;
        (255.0, s * 102.0, 64.0 * (1.0 - s))
    } else if t < 0.5 {
        let s = (t - 0.25) / 0.25;
        (255.0, 102.0 + s * 113.0, 0.0)
    } else if t < 0.75 {
        let s = (t - 0.5) / 0.25;
        (255.0 * (1.0 - s), 215.0 + s * 14.0, s * 255.0)
    } else {
        let s = (t - 0.75) / 0.25;
        (0.0, 229.0 + s * 26.0, 255.0 - s * 190.0)
    };
    format!(
        "rgb({:.0},{:.0},{:.0})",
        r.min(255.0),
        g.min(255.0),
        b.min(255.0)
    )
}

/// Client-side navigation from plain DOM handlers: push the URL, then
/// wake the router with a synthetic popstate — no full page reload, so
/// the wasm app, fonts and state all survive the hop. Wrapped in a view
/// transition where the browser has one: frozen chrome/map, body fades.
///
/// Keep the update callback *synchronous* — waiting on rAF/Promise before
/// the new snapshot made every hop feel laggy (click → stall → fade).
/// Map position stability comes from `--map-chrome-h` (listing-only,
/// never inherits short state/token chrome), not from delaying the hop.
pub fn navigate_client(path: &str) {
    let path = path.to_string();

    // collapse open dropdowns BEFORE the VT old snapshot
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let Ok(nodes) =
            doc.query_selector_all(".rating-menu, .brand-menu, .num-menu, .search-panel")
        {
            for i in 0..nodes.length() {
                if let Some(node) = nodes.item(i) {
                    let el: web_sys::HtmlElement = node.unchecked_into();
                    let _ = el.style().set_property("display", "none");
                }
            }
        }
    }

    let go = move || {
        if let Some(w) = web_sys::window() {
            let y = w.scroll_y().unwrap_or(0.0);
            if y > 1.0 {
                w.scroll_to_with_x_and_y(0.0, 0.0);
            }
            if let Ok(h) = w.history() {
                let _ = h.push_state_with_url(&JsValue::NULL, "", Some(&path));
                if let Ok(ev) = web_sys::PopStateEvent::new("popstate") {
                    let _ = w.dispatch_event(&ev);
                }
            }
        }
        // pin chrome height for the fixed map ASAP (no extra frames)
        measure_chrome_height();
    };

    let doc = web_sys::window().and_then(|w| w.document());
    let svt = doc.as_ref().and_then(|d| {
        js_sys::Reflect::get(d.as_ref(), &JsValue::from_str("startViewTransition"))
            .ok()
            .and_then(|v| v.dyn_into::<js_sys::Function>().ok())
    });
    match (svt, doc) {
        (Some(f), Some(d)) => {
            if let Some(root) = d.document_element() {
                let _ = root.class_list().add_1("vt-active");
            }
            let cb = Closure::once_into_js(go);
            let transition = f.call1(d.as_ref(), &cb).ok();

            let cleaned = std::rc::Rc::new(std::cell::Cell::new(false));
            let do_cleanup: std::rc::Rc<dyn Fn()> = {
                let cleaned = cleaned.clone();
                std::rc::Rc::new(move || {
                    if cleaned.replace(true) {
                        return;
                    }
                    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                        if let Some(root) = doc.document_element() {
                            let _ = root.class_list().remove_1("vt-active");
                        }
                    }
                    measure_chrome_height();
                })
            };

            let mut used_finished = false;
            if let Some(t) = transition.as_ref() {
                if let Ok(finished) = js_sys::Reflect::get(t, &JsValue::from_str("finished")) {
                    if let Ok(promise) = finished.dyn_into::<js_sys::Promise>() {
                        let do_cleanup = do_cleanup.clone();
                        let cleanup = Closure::once(
                            Box::new(move |_: JsValue| do_cleanup()) as Box<dyn FnMut(JsValue)>
                        );
                        let _ = promise.then(&cleanup);
                        cleanup.forget();
                        used_finished = true;
                    }
                }
            }
            if !used_finished {
                if let Some(w) = web_sys::window() {
                    let do_cleanup = do_cleanup.clone();
                    let cleanup = Closure::once(
                        Box::new(move |_: JsValue| do_cleanup()) as Box<dyn FnMut(JsValue)>
                    );
                    // matched to ~120ms CSS fade
                    let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(
                        cleanup.as_ref().unchecked_ref(),
                        160,
                    );
                    cleanup.forget();
                }
            }
            // safety net
            if let Some(w) = web_sys::window() {
                let cleanup = Closure::once(
                    Box::new(move |_: JsValue| do_cleanup()) as Box<dyn FnMut(JsValue)>
                );
                let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(
                    cleanup.as_ref().unchecked_ref(),
                    400,
                );
                cleanup.forget();
            }
        }
        _ => go(),
    }
}

/// Publish chrome heights on <html> without clobbering other inline styles.
///
/// - `--chrome-h` — every page (sticky thead, etc.)
/// - `--map-chrome-h` — **only** when `.map-pane` is in the DOM (home /
///   tokens listing chrome with pills). State/token pages have a shorter
///   chrome; writing that into the map variable made the map mount high
///   on the next listing hop and then drop when remeasured.
pub fn measure_chrome_height() {
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let (Ok(Some(chrome)), Some(root)) =
            (doc.query_selector(".site-chrome"), doc.document_element())
        {
            let h = chrome
                .unchecked_into::<web_sys::HtmlElement>()
                .offset_height();
            let root_el = root.unchecked_into::<web_sys::HtmlElement>();
            let px = format!("{}px", h);
            let _ = root_el.style().set_property("--chrome-h", &px);

            // listing chrome only — keep the last good map offset across
            // detail pages so the fixed map never inherits a short header
            if doc.query_selector(".map-pane").ok().flatten().is_some() {
                let _ = root_el.style().set_property("--map-chrome-h", &px);
            }
        }
    }
}

/// Clear map↔table hover classes (paths, solar dots, ranking rows).
pub fn clear_hover_sync() {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    for sel in [
        "svg.world-map path.map-sync-hover",
        ".solar-panel circle.map-sync-hover",
        "tr.row-sync-hover",
    ] {
        if let Ok(nodes) = doc.query_selector_all(sel) {
            for i in 0..nodes.length() {
                if let Some(node) = nodes.item(i) {
                    let el: web_sys::Element = node.unchecked_into();
                    let _ = el.class_list().remove_1(if sel.contains("tr.") {
                        "row-sync-hover"
                    } else {
                        "map-sync-hover"
                    });
                }
            }
        }
    }
}

/// Highlight a state on the map and its ranking row.
/// `scroll_row`: when true (map → table), scroll the row into view.
pub fn set_hover_sync(code: &str, scroll_row: bool) {
    clear_hover_sync();
    if code.is_empty() {
        return;
    }
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };

    // map path(s) — id is ISO code
    // a georegion lights up all its member states
    let mut ground = crate::data::member_codes(code);
    ground.push(code.to_string());
    for id in &ground {
        if let Ok(Some(path)) = doc.query_selector(&format!("svg.world-map path[id=\"{}\"]", id)) {
            let _ = path.class_list().add_1("map-sync-hover");
        }
    }
    // solar panel body (if any)
    if let Ok(Some(dot)) =
        doc.query_selector(&format!(".solar-panel circle[data-code=\"{}\"]", code))
    {
        let _ = dot.class_list().add_1("map-sync-hover");
    }
    // ranking row
    if let Ok(Some(tr)) = doc.query_selector(&format!("tr[data-code=\"{}\"]", code)) {
        let _ = tr.class_list().add_1("row-sync-hover");
        if scroll_row {
            // scrollIntoView options via JS object — web_sys feature flags
            // for ScrollIntoViewOptions vary; Reflect keeps this portable.
            // center the row in the viewport so the highlight is obvious
            // (nearest often leaves it under sticky chrome / half off-screen)
            let opts = js_sys::Object::new();
            let _ = js_sys::Reflect::set(
                &opts,
                &JsValue::from_str("block"),
                &JsValue::from_str("center"),
            );
            let _ = js_sys::Reflect::set(
                &opts,
                &JsValue::from_str("inline"),
                &JsValue::from_str("nearest"),
            );
            let _ = js_sys::Reflect::set(
                &opts,
                &JsValue::from_str("behavior"),
                &JsValue::from_str("smooth"),
            );
            if let Ok(fun) = js_sys::Reflect::get(tr.as_ref(), &JsValue::from_str("scrollIntoView"))
            {
                if let Ok(f) = fun.dyn_into::<js_sys::Function>() {
                    let _ = f.call1(tr.as_ref(), opts.as_ref());
                }
            }
        }
    }
}

/// What a piece of ground answers for right now: the state itself, or its
/// georegion when the table lists the region and not the state.
fn listed_code(state: &str) -> String {
    let has_row = |code: &str| {
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| {
                d.query_selector(&format!("tr[data-code=\"{}\"]", code))
                    .ok()
                    .flatten()
            })
            .is_some()
    };
    match crate::data::aggregate_of_state(state) {
        Some(region) if !has_row(state) && has_row(region) => region.to_string(),
        _ => state.to_string(),
    }
}

/// Wire every state path to navigate on click, and map→table hover sync.
/// Idempotent: repaint effects call this often — each path is wired once.
pub fn setup_click_handlers() {
    let window = web_sys::window().unwrap();
    let document = window.document().unwrap();

    let paths = document
        .query_selector_all("svg.world-map path[id]")
        .unwrap();
    for i in 0..paths.length() {
        if let Some(node) = paths.item(i) {
            let el: web_sys::Element = node.unchecked_into();
            if el.get_attribute("data-nav").is_some() {
                continue;
            }
            let _ = el.set_attribute("data-nav", "1");
            if let Some(id) = el.get_attribute("id") {
                // SVG path ids are ISO codes; navigate to the name slug.
                let href = crate::data::slug_for_code(&id)
                    .map(|s| format!("/state/{}", s))
                    .unwrap_or_else(|| format!("/state/{}", id.to_lowercase()));
                let code = id.clone();
                let code_click = id.clone();
                let click =
                    Closure::wrap(Box::new(move |_: web_sys::MouseEvent| {
                        match listed_code(&code_click) {
                            c if c == code_click => navigate_client(&href),
                            region => {
                                let slug = crate::data::slug_for_code(&region).unwrap_or_default();
                                navigate_client(&format!("/state/{}", slug));
                            }
                        }
                    })
                        as Box<dyn FnMut(web_sys::MouseEvent)>);
                let enter = Closure::wrap(Box::new(move |_: web_sys::MouseEvent| {
                    set_hover_sync(&listed_code(&code), true);
                })
                    as Box<dyn FnMut(web_sys::MouseEvent)>);
                let leave = Closure::wrap(Box::new(move |_: web_sys::MouseEvent| {
                    clear_hover_sync();
                })
                    as Box<dyn FnMut(web_sys::MouseEvent)>);

                let _ =
                    el.add_event_listener_with_callback("click", click.as_ref().unchecked_ref());
                let _ = el
                    .add_event_listener_with_callback("mouseenter", enter.as_ref().unchecked_ref());
                let _ = el
                    .add_event_listener_with_callback("mouseleave", leave.as_ref().unchecked_ref());
                click.forget();
                enter.forget();
                leave.forget();
            }
        }
    }
}
