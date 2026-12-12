# Open art, imagery, vector and sketch sources for the concept library

> **Status.** Research report from December 2026, kept here so model work can start from a fresh clone. It was written against revision `75ec796`, before the rename to Tokens4SNES landed, and nothing in it has been built, reviewed by CI or checked by an independent reviewer. Prototypes it mentions were scratch code outside the repository and are not published. **Speed figures:** every custom-model speed or latency figure in this report is an estimate with no parity tier. Stock figures quote repository receipts on the FastROM host bus model or an emulator, never real hardware. Where this report disagrees with the [start-here page](README.md) or a later owner decision, the start-here page wins.

Research note, Tokens4SNES picture track.
No repository file was edited. All licenses below were checked on 2026-12-11 unless marked otherwise.
This is engineering diligence, not legal advice. Before any binary release the owner reviews the
#49 manifest.

Status tags:
- **[verified]**: license text read today on the source's own page, repository LICENSE or README.
- **[verified-archive]**: the live page blocked automated reads today (Cloudflare or 403); the text was
  read from the Wayback Machine copy of the source's own page, snapshot date given.
- **[secondary]**: only third party pages or search snippets; recheck before use.
- **[unverified]**: from memory or not checked today.

Owner rules this note applies (wave-plan.md, decisions of this wave):
project-made or code-generated > CC0 or public domain > CC BY (and MIT, ISC, Apache-2.0, OGA-BY).
Never in ROM: NC, ND, SA (CC BY-SA), GPL or any copyleft art, commercial game assets or rips.
Best-looking 16-bit games are technique references only.

**Conflict to resolve first.** Issues #73, #74 and #75 currently say "Never train on or ship image
pixels from any dataset; pictures come from project art only." The owner's new priority list allows
CC0 and CC BY art. That line must be amended by the owner (suggested wording in section 5.4) before
any third party pixel or vector reaches a model or the ROM. Until then, everything below is
"candidate" only.

---

## 1. Open pixel art and tile sets usable in a ROM

| Source | License (exact name) | Evidence URL | Status | Notes |
| --- | --- | --- | --- | --- |
| Kenney (kenney.nl) | CC0 | https://kenney.nl/support ; per pack e.g. https://kenney.nl/assets/1-bit-pack | verified | Support page: "all game assets on the asset pages are public domain licensed (CC0)", "You're free to use them, even in commercial projects", "Attribution is not required." Each pack page links creativecommons.org/publicdomain/zero/1.0 as "CC0 License". Do not use the Kenney logo. |
| OpenGameArt.org (OGA) | per asset: CC0, CC-BY 3.0/4.0, OGA-BY 3.0/4.0, CC-BY-SA 3.0/4.0, GPL 2.0/3.0 | https://opengameart.org/content/faq | verified | FAQ: CC0 works "may be copied, modified, distributed ... without asking, crediting or notifying". CC-BY: credit must include title, creator, license notice and link; "You must indicate if you have made changes". OGA-BY is CC-BY minus the anti-DRM clause. Recommended credit line: "[asset name]" by [author] licensed [license]: [url]. |
| itch.io, CC0 filter | per asset, "Creative Commons Zero v1.0 Universal" set by the creator | https://itch.io/game-assets/assets-cc0 and https://itch.io/game-assets/assets-cc0/tag-pixel-art | verified (counts today: 3,038 CC0 assets, 1,367 tagged pixel art) | Example: https://0x72.itch.io/dungeontileset-ii shows "Code license MIT, Asset license Creative Commons Zero v1.0 Universal". The field is creator-set and unreviewed; comment threads on several packs ask "CC0 or CC-BY?". Treat as OGA-level risk. |
| Lospec palette list | no license stated | https://lospec.com/palette-list ; https://lospec.com/terms-and-conditions | verified (absence) | Neither the list page nor the terms page grants or reserves rights in palettes; terms are generic shop terms. A palette is a short list of colours and probably not protectable, but there is no grant. Use only as reference; author project palettes from the 15-bit BGR555 space (also required by the AGENTS.md "Look" rule). Record "reference only" in the manifest if one inspired a ramp. |
| DawnLike tileset (OGA) | CC-BY 4.0, author DragonDePlatino | https://opengameart.org/content/dawnlike-16x16-universal-rogue-like-tileset-v181 | verified | Good 16x16 roguelike coverage; attribution needed. |
| Dungeon Crawl Stone Soup tiles (OGA) | CC0 | https://opengameart.org/content/dungeon-crawl-32x32-tiles | verified | 32x32, large monster and item vocabulary; downscale to 16x16 is hard work. |
| LPC (Liberated Pixel Cup) and derivatives | CC-BY-SA 3.0 and GPL 3.0 | (OGA LPC collection) | excluded by rule | Also exclude every OGA asset described as "based on LPC", "LPC compatible", "edit of". |

### 1.1 How to filter OGA reliably
The advanced search exposes license term ids (read from the form today,
https://opengameart.org/art-search-advanced):

```
CC0 = 4      CC-BY 3.0 = 2      CC-BY 4.0 = 17981   OGA-BY 3.0 = 10310   OGA-BY 4.0 = 31772
CC-BY-SA 3.0 = 3   CC-BY-SA 4.0 = 17982   GPL 2.0 = 5   GPL 3.0 = 6
art type: 2D Art = 9, Texture = 14
```

Query: `https://opengameart.org/art-search-advanced?field_art_type_tid[]=9&field_art_licenses_tid[]=4&items_per_page=24`.
Today: CC0 2D art ends at page 338 (about 8,100 entries); CC0 + CC-BY + OGA-BY 2D art ends at
page 584 (about 14,000 entries).

Rules for a reliable OGA ingest:
1. The filter is a union: it returns any entry that lists the license among several. That is fine
   for OGA's "A or B" multi-licensing (pick CC0), but the scraper must re-read the asset page's
   "License(s):" field (`field-name-field-art-licenses`) and author field
   (`field-name-author-submitter`) and store them; never trust the search page alone.
2. Also store the description and "Copyright/Attribution Notes" text. Reject automatically if they
   mention: LPC, "based on", "edit of", "derived", "remix of" (unless the parent is also checked),
   "ripped", "sprite rip", any commercial game, console or studio name, or "non-commercial".
3. Courtesy credit requests on CC0 pages are common (seen today on "Zelda-like tilesets and
   sprites", CC0, ArMM1998: comments say "credit at the very least"). Credit every author anyway.
4. Titles that name commercial games ("Zelda-like") are a style-confusion and trademark risk even
   when CC0: do not ship them as-is; use only as technique reference or rework.
5. OGA honours take-down requests; snapshot the page HTML and hash it at ingest time.
6. Per-asset risk: OGA reviews public-domain uploads but cannot verify that an uploader owned the
   art. Expect a few percent mislabeled entries; only a human pass on every asset that reaches the
   ROM catches them.

Do not scrape OGA hard: polite rate, generic user agent, cache everything once.

---

## 2. Public domain or CC0 imagery (reference or conversion)

| Source | License | Evidence URL | Status | Machine flag | Notes |
| --- | --- | --- | --- | --- | --- |
| Smithsonian Open Access | CC0 for items marked with the CC0 icon | https://www.si.edu/openaccess ; https://www.si.edu/termsofuse ; https://github.com/Smithsonian/OpenAccess (repo license CC0-1.0, archived) | verified | API metadata `usage.access == "CC0"` [unverified field name] | Over 5.2 million 2D and 3D items. Terms: "Content marked with the Creative Commons Zero icon is made available under the Creative Commons Zero (CC0) license ... may be used for commercial and noncommercial purposes". Warning in the same terms: "The Smithsonian does not guarantee that all Content marked with the icon is free from rights held by third parties." |
| The Met Open Access | CC0 | https://metmuseum.github.io/ (Met's own API page); https://github.com/metmuseum/openaccess | verified (policy page returned HTTP 429; API page read) | `isPublicDomain: true` | "more than 470,000 artworks ... for unrestricted commercial and noncommercial use ... waived all copyright ... using the Creative Commons Zero license." |
| Rijksmuseum | Public Domain Mark or CC0 where shown; some restrictions | https://www.rijksmuseum.nl/en/research/conduct-research/data/policy | verified | per-object rights statement | "much of the information and data ... can be freely used, including for commercial purposes ... In some cases, however, usage restrictions apply, which are clearly indicated." Check each object's statement. |
| Art Institute of Chicago | CC0 for public domain images | https://www.artic.edu/open-access/open-access-images (Wayback snapshot 2026-11-25) ; API docs https://api.artic.edu/docs | verified-archive | `is_public_domain: true` in the API search | "free, unrestricted use of over 50,000 images ... under the Creative Commons Zero (CC0) designation and the Terms and Conditions of this website." Requested caption: "Artist. Title, Date. The Art Institute of Chicago." Live site and API were behind a Cloudflare challenge today. |
| NASA | Not copyrighted in general; insignia, logotype and identifiers are not public domain | https://www.nasa.gov/nasa-brand-center/images-and-media/ | verified | none | "The NASA Insignia, Logotype, identifiers, and imagery are not in the public domain." Commercial use "must not explicitly or implicitly convey NASA's endorsement". Third-party copyrighted images on NASA sites are marked and excluded. For space kits: use as reference only, strip any logo, flag, mission patch or astronaut likeness. |
| Wikimedia Commons | per file; only free licenses or PD accepted, but includes CC BY-SA and GFDL | https://commons.wikimedia.org/wiki/Commons:Licensing | verified | API `extmetadata.LicenseShortName`, `License` | "only accepts media that are explicitly freely licensed, or that are in the public domain in at least the United States and in the source country". Most user photos are CC BY-SA, which is excluded. Accept only PD, CC0, CC BY. PD-Art photos of old paintings are PD in the US but not everywhere. |
| Openverse API | aggregator; license per result | https://api.openverse.org/v1/ ; terms https://docs.openverse.org/terms_of_service.html | verified | query `license=cc0,pdm` or `license_type=commercial,modification` | Tested today: `/v1/images/?q=lighthouse&license=cc0,pdm` returns 240 results with `license`, `license_url`, `creator`, `foreign_landing_url`. Terms: Openverse "does not verify its licensing status ... You are responsible for independently verifying". PDM is a mark, not a license; treat PDM results as unverified until the landing page is checked. Use it as a search tool only, then verify on the provider. |

Use in this project: reference and colour studies (light, materials, silhouettes, period objects),
and optional host-side conversion experiments. Downscaled paintings and photos make poor 16x16
tiles; expect them to be references, not ROM art.

---

## 3. Open vector and icon sets (seeds for shape programs)

Counts are SVG files in the repository default branch today (GitHub tree API), not distinct concepts.

| Set | License | Evidence | Status | SVG count | Fit |
| --- | --- | --- | --- | --- | --- |
| game-icons.net | "Creative Commons 3.0 BY or CC0 if mentioned below" (per contributor folder) | https://github.com/game-icons/icons/blob/master/license.txt | verified | 4,239 | Best concept breadth for objects, creatures, tools, weapons; one-colour silhouettes on a square. Attribution per author folder (Lorc, Delapouite, ...). Fantasy and RPG bias. |
| Twemoji (maintained fork jdecked/twemoji) | Graphics CC-BY 4.0; code MIT | https://github.com/jdecked/twemoji README and LICENSE-GRAPHICS | verified | 4,009 | Flat colour, few colours per glyph, recognisable at small sizes. Many entries are skin-tone, flag and sequence variants; about 1,400 distinct non-flag, non-people concepts [estimate]. README accepts a mention in an About section. |
| Microsoft Fluent Emoji | MIT (repository LICENSE) | https://github.com/microsoft/fluentui-emoji | verified (LICENSE); the README has no separate art statement | 3,145 Flat SVGs (includes skin tones) | Flat style is close to SNES-friendly flat shading. MIT notice must be kept. |
| Noto Emoji | "Tools and most image resources are under the Apache license, version 2.0"; fonts OFL 1.1 | https://github.com/googlefonts/noto-emoji README | verified | not counted | "most": flags and some subfolders differ; check per folder. |
| OpenMoji | CC BY-SA 4.0 | https://github.com/hfg-gmuend/openmoji README | verified | n/a | **Excluded** (share-alike). |
| Material Symbols / Material Icons | Apache-2.0 | https://github.com/google/material-design-icons LICENSE | verified | more than 1,000 symbol folders (API listing caps at 1,000) | UI pictograms; weak for scene subjects. Google trademark terms apply to the name, not the glyphs. |
| Tabler Icons | MIT | https://github.com/tabler/tabler-icons LICENSE | verified | 5,561 outline | Stroke icons; good as polyline programs. UI bias. |
| Lucide | ISC; icons derived from Feather are MIT (list in the LICENSE) | https://github.com/lucide-icons/lucide LICENSE | verified | 2,184 | Keep both notices. |
| Phosphor (core) | MIT | https://github.com/phosphor-icons/core LICENSE | verified | 1,512 per weight | Six weights. |
| Font Awesome Free | Icons CC BY 4.0 (SVG and JS); fonts SIL OFL 1.1; code MIT | https://github.com/FortAwesome/Font-Awesome LICENSE.txt | verified | 2,883 (includes brands) | **Exclude the brands folder** (trademarks). |
| Iconoir, Heroicons, Bootstrap Icons, Feather | MIT | GitHub repository license field | verified (license field only) | not counted | UI sets; low priority. |
| Remix Icon | custom "NOASSERTION" on GitHub | https://github.com/Remix-Design/RemixIcon | unverified (license moved off Apache-2.0 [unverified]) | n/a | Skip until checked. |
| Noun Project | per icon: Public Domain mark, or CC BY 3.0 | https://thenounproject.com/legal/terms-of-use/ | verified | n/a | **Do not bulk ingest.** Terms forbid "data mining, robots, scraping or similar" and "'crawl,' 'scrape,' or 'spider'"; CC BY icons on "items for resale" need a fee or "full attribution in legible font on the item". Hand-picked PD icons only, if ever. |
| Quick Draw | CC BY 4.0 ("made available by Google, Inc. under the Creative Commons Attribution 4.0 International license") | https://github.com/googlecreativelab/quickdraw-dataset README | verified (repo archived) | 345 categories, about 50 million drawings [unverified count today] | Owner approved as a shape prior with credit. |

---

## 4. Sketch and vector drawing datasets

| Dataset | License | Evidence | Status | Size | Verdict |
| --- | --- | --- | --- | --- | --- |
| Quick Draw | CC BY 4.0 | as above | verified | 345 classes | **Use** (owner approved): stroke order and simplification priors for the shape-program writer, concept frequency. Doodles are crude; use for topology and pose, not looks. |
| TU Berlin "How Do Humans Sketch Objects?" (Eitz, Hays, Alexa 2012) | "The sketch dataset is licensed under a Creative Commons Attribution 4.0 International License." | https://cybertron.cg.tu-berlin.de/eitz/projects/classifysketch/ (live page HTTP 404 today; text read from the Wayback copy); https://archive.cg.tu-berlin.de/?p=42 | verified-archive | 20,000 SVG sketches, 250 categories, 80 each | **Use**: higher quality than Quick Draw, SVG strokes, many overlapping classes. Pin the archived zip hash. |
| Creative Sketch (DoodlerGAN, Facebook Research) | Code MIT; dataset terms not stated in the README | https://github.com/facebookresearch/DoodlerGAN | unverified for data | birds and creatures | **Hold** until the dataset's own terms are found. |
| Sketchy database (Sangkloy et al. 2016) | not found | search today, no license page | secondary | 75,471 sketches, 125 classes, paired with ImageNet photos | **Exclude** (no license; photos are ImageNet). |
| SketchyScene | "Creative Commons Attribution-NonCommercial-ShareAlike 3.0 License with 996 ICU clause" (README), although GitHub's license field says MIT for the code | https://github.com/SketchyScene/SketchyScene | verified | scene sketches | **Exclude** (NC, SA, extra clause). Note the misleading repo license field: always read the README and data terms. |

---

## 5. Provenance at scale for the #49 rights manifest

### 5.1 One record per ingested file (JSON Lines or TOML array, committed as text; payloads not committed if large)

```
id               stable project id, e.g. "oga:dungeon-crawl-32x32-tiles/tiles.png"
source_page      landing page URL (the page where the license is shown)
download_url     exact file URL
retrieved_at     ISO date
sha256_original  hash of the downloaded bytes
license_spdx     SPDX id or LicenseRef: CC0-1.0, CC-BY-3.0, CC-BY-4.0, MIT, ISC, Apache-2.0,
                 LicenseRef-OGA-BY-3.0, LicenseRef-OGA-BY-4.0, LicenseRef-PD-US-Gov, LicenseRef-PDM-1.0
license_evidence URL of the license text or page + sha256 of the saved page snapshot
license_text     the exact sentence copied from the page (as in sections 1 to 4)
author           creator name as shown; contributor folder for game-icons
attribution      ready-to-print credit line (OGA format: "title" by author licensed X: url)
modifications    "repaletted to 4bpp, downscaled 32->16, redrawn outline" (CC BY needs this)
derived_from     list of parent ids (transitive: a ROM tile inherits every parent's obligations)
use              rom | training | reference-only
trademark_check  pass | fail | n/a  (names, logos, flags, brands, game titles)
reviewer, review_date
sha256_outputs   hashes of every converted tile sheet or shape program that cites this id
```

For ROM assets, the converter writes `derived_from` automatically, and the build emits a
credits table from the manifest so the in-game credits and the README never drift.
REUSE-style SPDX headers (`SPDX-License-Identifier`, `SPDX-FileCopyrightText`) on any committed
text form of converted art make each file self-describing.

### 5.2 Ingest rule (host tool in Rust, fails closed)
1. Allowlist only: `CC0-1.0`, `LicenseRef-PDM-1.0` (only with a verified upstream PD reason),
   `LicenseRef-PD-US-Gov`, `CC-BY-3.0`, `CC-BY-4.0`, `LicenseRef-OGA-BY-3.0`, `LicenseRef-OGA-BY-4.0`,
   `MIT`, `ISC`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`.
2. Reject anything else, including missing, "unknown", "free", "royalty-free", custom licenses,
   any `-NC`, `-ND`, `-SA`, GPL, LGPL, AGPL, GFDL, OFL (font-only; not on the art allowlist).
3. Reject if any required field is empty, if `sha256_original` does not match a fresh download,
   or if the saved license page no longer shows the recorded license (licenses drift).
4. Reject on keyword hits in title, description or tags: LPC, rip, ripped, fan art, "based on",
   "edit of", commercial game, console or studio names, brand names, "non-commercial".
5. Transitive check: an output is allowed only if every `derived_from` parent passes 1 to 4.
6. `use = rom` additionally needs a human `reviewer` entry; `use = training` needs the owner's
   amended rule (5.4); `reference-only` never reaches a build or a training set.
7. A CI test (same shape as the existing screenshot inventory check in #49) fails if any ROM tile
   bank, palette or shape-program table has a hash with no manifest record, or a record with a
   non-allowlisted license; tests plant one bad record and one unlisted asset.

### 5.3 Snapshotting
Save every license page and the asset page HTML at ingest (scratch or a release-only artifact
store, not git), hash it, and store the hash in `license_evidence`. Use the Wayback Machine URL as a
second witness when a site blocks automated reads (AIC, TU Berlin today).

### 5.4 Suggested owner amendment for #73 to #75
Replace "Never train on or ship image pixels from any dataset; pictures come from project art only"
with: "Pictures come from project art first. Third party pixels or vectors may be used only when the
manifest records an allowlisted license (CC0, public domain, CC BY, MIT, ISC, Apache-2.0, OGA-BY)
verified on the source page, a human review for ROM use, and attribution in the credits. Photo and
caption datasets (COCO, Flickr, ImageNet) stay text-only."

---

## 6. Recommendation: first sources

Ranked by value for the concept library and kits, with effort and risk. Concept counts are
[estimates] of distinct nameable subjects after removing variants.

| # | Source | Role | Expected distinct concepts | Conversion effort to 4bpp SNES | Quality risk |
| --- | --- | --- | --- | --- | --- |
| 1 | **Project-made and code-generated** (kit composer tiles, shape programs, procedural generators for terrain, sky gradients via HDMA, water, snow, brick, windows, stars) | All kit bases and the house style | unbounded for procedural families; about 200 hand-drawn hero subjects per year of effort | native | Low legal risk; quality depends on authoring time. This is the only way to get seamless metatiles and one consistent look. |
| 2 | **Kenney CC0 pixel packs** (1-Bit Pack 1,078 16x16 assets, Roguelike RPG Pack 1,700, Micro Roguelike 320, Tiny Town, Tiny Dungeon, Tiny Farm, Tiny City, Pico-8 City, Pixel Platformer and food expansion) | Seed tiles for town, farm, dungeon, city, interiors; object sprites | about 600 to 1,000 | Low: already 16x16 or 8x8 on small palettes; quantise to 15 colours + transparent per 4bpp palette, re-ramp to project palettes, add outlines. A Rust converter plus a human pass, about 1 to 3 minutes per tile after setup. | Kenney's look is well known and simple; packs differ in scale and palette. Must be repaletted and partly redrawn to match the house style. No legal risk (CC0). |
| 3 | **game-icons.net (CC BY 3.0, 4,239 SVG)** | Silhouette library for shape-program seeds and the fallback "nearest category" sprite | about 3,000 | Medium: rasterise silhouettes at 16 or 32 px, auto-simplify, then the shape-program writer adds 2 to 4 shade ramps. Fully automatic for training data; per-subject human touch-up for ROM use. | Fantasy and weapon bias; fine detail collapses at 16 px. Per-author attribution required (folder names). |
| 4 | **Quick Draw (CC BY 4.0) + TU Berlin sketches (CC BY 4.0)** | Training data for the shape-program writer and critic (stroke topology, part layout); concept frequency for library priority | about 450 combined (345 + 250 classes with overlap) | None for training (vector to shape tokens). Not intended as ROM art. | Doodle quality is low; use as structure prior only. Credit both. |
| 5 | **Twemoji (CC BY 4.0) or Fluent Emoji Flat (MIT)** | Coloured flat-vector seeds: food, animals, plants, weather, vehicles, household objects, which game-icons lacks | about 1,400 | Medium-low: flat fills map well to SNES palettes; rasterise at 16 or 32 px, quantise, add pixel outline. | Emoji style reads as "modern phone"; needs repaletting and pixel cleanup to fit 1991 to 1995 colour. Exclude people, flags and logos. |

Secondary, selective: OGA CC0 and CC-BY 2D art (about 14,000 entries) and itch.io CC0 packs (3,038)
for biome tilesets the project lacks (forest, snow, desert, dungeon), with the section 1.1 vetting.
High per-asset review cost; take whole packs from a few trusted authors rather than thousands of
single uploads. Museum CC0 images (Smithsonian, Met, AIC, Rijksmuseum) and NASA: reference only.

Coverage check: 1 + 2 + 3 + 5 gives roughly 4,000 to 5,000 distinct candidate concepts before
deduplication against WordNet synsets; after merging synonyms expect about 2,500 to 3,500 usable
library subjects, which meets "thousands" only if game-icons and emoji silhouettes count as library
entries (shape programs) rather than hand-finished sprites.

### What the project still has to draw
- The house style itself: palette ramps per kit, outline rule, light direction, dithering rule,
  so imported seeds converge on one look (period 1991 to 1995 colour, no neon).
- Every kit base: seamless ground, water, sky, wall and floor metatiles with corner and edge
  variants for city, forest, snow, desert, interiors and space; no open pack covers SNES-style seams
  and 4bpp palette sharing.
- Large scene backdrops (BG1 and BG2 parallax layers, horizons, starfields, HDMA gradients).
- People and creatures with consistent proportions and poses (open packs mix scales; LPC, the
  biggest character base, is excluded).
- Japan-specific and recent objects (Wikidata recency list), and project landmarks (lighthouse,
  radio mast, Midnight Signal props).
- Generic replacements for anything with a brand, logo, flag or game-title association.
