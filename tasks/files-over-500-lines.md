---
tags: cyberstates, task, finding
alias: files over 500 lines
kind: task
status: open
found: 2026-12-31, in four-georegions
serves: cyberstates.net
lane: contained
---

# six source files are over the 500-line limit

## what is wrong

`src/data.rs` holds 1010 lines, `src/bin/prerender.rs` 1500 lines `src/pages/home.rs` 950, `src/pages/tokens.rs` 690, `src/bin/update_market_data.rs` 571 and `src/pages/solar_map.rs` 559 (branch feat/four-georegions, 2026-12-31). All were over before that work and grew in it; the review of cyberstates#4 named them.

## how anyone sees it

`wc -l src/data.rs src/bin/prerender.rs src/pages/home.rs src/pages/tokens.rs src/bin/update_market_data.rs src/pages/solar_map.rs`

## what closes it

The redirect writer leaves `prerender.rs` and the map painting leaves `home.rs`, and the visa and token tables leave `data.rs`; the map painting of `tokens.rs`, the price sources of `update_market_data.rs` and the labels of `solar_map.rs` become modules; each as a change of its own with no change in what the site shows.
