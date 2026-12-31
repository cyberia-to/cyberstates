---
tags: cyberstates, task, finding
alias: narrow header overlap
kind: task
status: open
found: 2026-12-31, in four-georegions
serves: cyberstates.net
lane: contained
---

# on a narrow window the logo runs under the buttons

## what is wrong

`style.css`, `.logo-zone { flex: 1 1 0; min-width: 0; }` with `.logo { white-space: nowrap; }`: when the top line is short of room the logo's box shrinks and its text does not, so "States" is drawn under the first button. On a phone the rating button also covers the DOCTRINE button.

## how anyone sees it

https://cyberstates.net/ at 760 px wide: the logo's text ends near 240 px and the STATES button starts at 193 px. At 390 px: the rating button spans 148–236 px and DOCTRINE 139–224 px on the same line.

## what closes it

No two parts of the top line overlap at any width from 360 px up.
