---
tags: cyberstates, task, finding
alias: files over 500 lines
kind: task
status: open
found: 2026-12-31, in four-georegions
serves: cyberstates.net
lane: contained
---

# two source files are far over the 500-line limit

## what is wrong

`src/bin/prerender.rs` holds 1500 lines and `src/pages/home.rs` 950 (branch feat/four-georegions, 2026-12-31). Both were over before that work and grew in it; the review of cyberstates#4 named them.

## how anyone sees it

`wc -l src/bin/prerender.rs src/pages/home.rs`

## what closes it

The redirect writer leaves `prerender.rs` and the map painting leaves `home.rs`, each as a change of its own with no change in what the site shows.
