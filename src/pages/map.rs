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

/// How long the pointer must rest on a state before the table goes to it.
/// Every way from the map to the table crosses other states: a pointer on the
/// move lights them and leaves the table where it is.
const REST_MS: u64 = 180;

thread_local! {
    static RESTING: std::cell::RefCell<Option<leptos::prelude::TimeoutHandle>> =
        const { std::cell::RefCell::new(None) };
}

fn cancel_rest() {
    if let Some(handle) = RESTING.with_borrow_mut(|r| r.take()) {
        handle.clear();
    }
}

/// The pointer moved over a state: bring its row once the pointer rests.
fn bring_row_at_rest(code: String) {
    cancel_rest();
    let handle = leptos::prelude::set_timeout_with_handle(
        move || point_at_row(&code),
        std::time::Duration::from_millis(REST_MS),
    );
    RESTING.with_borrow_mut(|r| *r = handle.ok());
}

fn unmark(selector: &str, class: &str) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if let Ok(nodes) = doc.query_selector_all(selector) {
        for i in 0..nodes.length() {
            if let Some(node) = nodes.item(i) {
                let el: web_sys::Element = node.unchecked_into();
                let _ = el.class_list().remove_1(class);
            }
        }
    }
}

fn clear_map_light() {
    unmark("svg.world-map path.map-sync-hover", "map-sync-hover");
    unmark(".solar-panel circle.map-sync-hover", "map-sync-hover");
}

/// Clear map↔table hover classes (paths, solar dots, ranking rows).
pub fn clear_hover_sync() {
    cancel_rest();
    clear_map_light();
    unmark("tr.row-sync-hover", "row-sync-hover");
}

/// A row is under the pointer: light the row and its state on the map.
pub fn set_hover_sync(code: &str) {
    clear_hover_sync();
    light_on_map(code);
    mark_row(code);
}

/// Light a state on the map, alone.
fn light_on_map(code: &str) {
    clear_map_light();
    if code.is_empty() {
        return;
    }
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };

    // map path(s) — id is ISO code
    // a georegion lights up all the ground in it, a state all of its pieces
    for id in &crate::data::ground_of(code) {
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
}

fn mark_row(code: &str) -> Option<web_sys::Element> {
    let doc = web_sys::window()?.document()?;
    let row = doc
        .query_selector(&format!("tr[data-code=\"{}\"]", code))
        .ok()??;
    let _ = row.class_list().add_1("row-sync-hover");
    Some(row)
}

/// Is the row readable where it is, between the table head and the dock?
fn row_in_sight(row: &web_sys::Element) -> bool {
    let edge = |sel: &str| {
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.query_selector(sel).ok().flatten())
            .map(|e| e.get_bounding_client_rect())
    };
    // the head cells are the sticky part, the thead scrolls away
    let top = edge(".cyber-table thead th").map_or(0.0, |r| r.bottom());
    let bottom = edge(".search-dock").map_or(f64::MAX, |r| r.top());
    let r = row.get_bounding_client_rect();
    r.top() >= top && r.bottom() <= bottom
}

/// The pointer rests on a state of the map: mark its row, and scroll to it
/// only when it is out of sight. The mark outlives the map hover, so the row
/// is still there when the pointer reaches the table.
fn point_at_row(code: &str) {
    unmark("tr.row-sync-hover", "row-sync-hover");
    if let Some(tr) = mark_row(code) {
        if !row_in_sight(&tr) {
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
fn listed_code(path_id: &str) -> String {
    let (state, region) = crate::data::ground_owner(path_id);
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
    match region {
        Some(region) if !has_row(&state) && has_row(region) => region.to_string(),
        _ => state,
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
                // a path is a piece of ground (`MY`, `MY-ATLA`): it opens what
                // the table lists for it, the state or the georegion
                let code = id.clone();
                let under = id.clone();
                let click = Closure::wrap(Box::new(move |_: web_sys::MouseEvent| {
                    let listed = listed_code(&id);
                    let slug = crate::data::slug_for_code(&listed)
                        .unwrap_or_else(|| listed.to_lowercase());
                    navigate_client(&format!("/state/{}", slug));
                })
                    as Box<dyn FnMut(web_sys::MouseEvent)>);
                let enter = Closure::wrap(Box::new(move |_: web_sys::MouseEvent| {
                    let listed = listed_code(&code);
                    light_on_map(&listed);
                    bring_row_at_rest(listed);
                })
                    as Box<dyn FnMut(web_sys::MouseEvent)>);
                let moved = Closure::wrap(Box::new(move |_: web_sys::MouseEvent| {
                    bring_row_at_rest(listed_code(&under));
                })
                    as Box<dyn FnMut(web_sys::MouseEvent)>);
                let leave = Closure::wrap(Box::new(move |_: web_sys::MouseEvent| {
                    cancel_rest();
                    clear_map_light();
                })
                    as Box<dyn FnMut(web_sys::MouseEvent)>);

                let _ =
                    el.add_event_listener_with_callback("click", click.as_ref().unchecked_ref());
                let _ = el
                    .add_event_listener_with_callback("mouseenter", enter.as_ref().unchecked_ref());
                let _ = el
                    .add_event_listener_with_callback("mousemove", moved.as_ref().unchecked_ref());
                let _ = el
                    .add_event_listener_with_callback("mouseleave", leave.as_ref().unchecked_ref());
                click.forget();
                enter.forget();
                moved.forget();
                leave.forget();
            }
        }
    }
}
