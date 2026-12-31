---
tags: cyberstates, task, finding
alias: doctrine roll count
kind: task
status: open
found: 2026-12-31, in four-georegions
serves: cyberstates.net
lane: contained
---

# the doctrine counts 281 listings, the table 282

## what is wrong

`doctrine.md` line 170, § 9: "By this test the roll today counts 281". `states/` holds 282 files and the site's own counter says 282: 232 states of Earth, 4 georegions, 46 bodies of the solar system. The number is written by hand, so it goes stale with every listing. The sentence also does not say whether the four regions, which are sums, are counted.

## how anyone sees it

`ls states/*.toml | wc -l`, and the counter at the foot of https://cyberstates.net/ with all three classes on.

## what closes it

The number comes from the roll at build, or the sentence carries no number.
