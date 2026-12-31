---
tags: cyberstates, task, finding
alias: market data stopped
kind: task
status: open
found: 2026-12-31, in four-georegions
serves: cyberstates.net
lane: contained
---

# the market data has not been refreshed since 2026-11-01

## what is wrong

The site shows a 24H column and the ratings growth pace, death pace, capital gain and capital loss, all computed from `money_supply_b_usd` / `token_price_usd` against their `_prev` twins. The last commit that wrote those fields is `chore: daily market data refresh 2026-11-01` (bdce2f0a). What reads as today's change is the change of 2026-10-31 to 2026-11-01.

## where

- `.github/workflows/deploy.yml`, lines 5–9: "including the daily automated commits made by the cyberstates-refresh systemd timer on the server". That server was retired; front-primary has no systemd and no crontab for the user `cyber`.
- `src/bin/update_market_data.rs` is the updater; it needs `EXCHANGERATE_API_KEY` in its environment.

## how anyone sees it

`git log origin/main --format='%ad %s' --date=short | grep -m1 refresh`

## what closes it

The updater runs daily on a machine we keep, its commit reaches the live site, and the site says the date of its data.
