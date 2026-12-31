---
tags: cyberstates, task
alias: four georegions, atlantis
kind: task
status: open
owner: the owner's sessions
serves: cyberstates.net
lane: contained
date: 2026-12-31
---

# four georegions

The owner, 2026-12-31: "we decide to split geopolitically earth into 4 fundamental georegions: Americas, Eurasia, Africa, Atlantis: ocean including ALL islands, plus Antarctica and Australia. Eurasia and Africa is split by suez which belongs to atlantis. … I expect that here I could see 4 regions instead of 5 … all other stats on cyberstates must be rewired."

The owner, the same day, on the first build: "parts of islands that belong to a materic country are defined as the parts of Atlantis, and mother countries hold kind of a share in Atlantis … so color accordingly and count accordingly", and "we have to fix the ux — its interface in two lines and the map you see cut some parts".

## what is built

- one definition, `src/georegions.rs`; every Earth state's `region` in `states/` is one of the four, and the build refuses any other word.
- the ground decides: a state is at home on its mainland, and `georegions/shares.toml` holds the part of its land and people in another region, measured by `scripts/georegion_shares.py`. The map is cut the same way: north Borneo, Sicily, Hawaii and Hainan are Atlantis, Sinai is Eurasia.
- the sums of the regions and of Earth are computed from those parts at build; the hand-written ones had drifted since 2026-08-05 (Eurasia $77,366B written, $77,443B summed).
- moved: Antarctica, Guadeloupe and Martinique to Atlantis; Bir Tawil to Africa; Oceania's 71 states to Atlantis; Europe, Asia, the Middle East and the post-Soviet states to Eurasia; North and Latin America to the Americas.
- the map wears the regions' colors when only the regions are listed; the doctrine carries them as Appendix C; old addresses redirect.

## choices made, the owner's to change

- capital is divided between the regions of a state by its people: no source gives money by island.
- an island is ground the coastline file (Natural Earth 1:10m) draws apart from the mainland. It draws tidal rivers as coast, so Montreal, Manhattan and the outer Ganges delta are Atlantis; an island in a lake is not, the Caspian included.
- Hong Kong is at home in Eurasia (Kowloon) with a share in Atlantis; Macau is drawn as islands alone and is Atlantis whole.
- territory counts land, so the ocean's 360M km² is in Atlantis's definition and not in its territory number.
- Suez is not a listing: it has no measured population or capital of its own apart from Egypt's.
- Oceania's code OCNA and token OCN became ATLA; the token's name, Archipelago, stayed.

## sources searched

The owner asked for earlier chats and artifacts on this idea. Searched on 2026-12-31 for Atlantis, georegion and the like: the local sessions of Claude Code, Codex, Kimi and Grok, every repository under `~/cyber`, the code and issues of cyberia-to, Google Drive. Nothing earlier than the request itself was found. Chats on claude.ai cannot be read from here.

## done when

https://cyberstates.net/ lists four regions, and cyberia.my's copy of the roll (`cyberia-my/src/earth_states.json`) carries the same four.
