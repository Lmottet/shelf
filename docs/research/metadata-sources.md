# Metadata sources: authors, series, works, page counts

Outcome: a dated record. The lookup code has changed since (ADR 0012, `apps/api/src/lookup/`).

Research for [#70](https://github.com/Lmottet/shelf/issues/70) (map [#69](https://github.com/Lmottet/shelf/issues/69)).
Decisions that build on it: Authors & Series in the catalogue ([#71](https://github.com/Lmottet/shelf/issues/71)) and Reading progress & page count ([#73](https://github.com/Lmottet/shelf/issues/73)).
Data gathered on 2026-12-21 from live Open Library responses, the Google Books discovery document and the Google Books legacy feed.

## TL;DR

- **Coverage of recent French editions is the main gap, and Open Library has it.** Open Library found 14 of 22 ISBNs. Measured fairly, it found only **1 of the 9** ISBNs found through Google search, and those 9 are mostly 2023+ French releases (Fourth Wing FR, Onyx Storm FR, La Martinière reissues, Rageot's Holly Black). Google found **13 of the 13** ISBNs found through Open Library search.
- **Authors: use the Work, not the Edition.** On Open Library, the authors listed on the Edition include translators (6 of 14), unrelated people (2), misspelled duplicate author records (2), or nobody at all (3 of 14). The Work's `authors` field was right in 13 of 14 cases. Open Library author records have stable ids (`OL…A`), `alternate_names`, and `remote_ids` (Wikidata, ISNI, VIAF, Goodreads…). Google gives plain name strings only, with translators mixed in and no ids.
- **Series: Open Library has a new structured series model (2026), but it is sparse.** Work → `series[{series:{key:/series/OL…L}, position:"2"}]`. It covered 8 of 14 found Editions, and only English-original works. Positions are **free strings** (`"4"`, `"0.5"`, `"3.5"`, `"1-4"`, `"1.5, 3.5"`) and use publication order (ACOFAS = `"4"`, not 3.5). French-original series (La Passe-Miroir, Ewilan) have no structured series. Google's v1 schema has `seriesInfo` with an **integer** `orderNumber` and a display-only string `bookDisplayNumber`. Its coverage is **unverified** (see Open items).
- **Works: Open Library groups French translations under the English Work for big titles** (ACOTAR FR is in a 38-edition Work). Many French Editions are still orphan single-edition Works, including the two halves of a split translation. Google has no Work concept: each Edition is its own volume id.
- **Page count: only the Edition-level number is usable.** Open Library `number_of_pages`: 11 of 14 found. Google page count (legacy feed): 18 of 22 non-zero. Together they cover **21 of 22**. Where both exist they agree within 0–4 pages (one gap of 14). Open Library's work-level `number_of_pages_median` mixes all languages (ACOFAS: median 259 vs 336 for the French Edition), so #73 can't use it.
- **Subjects/genres are noisy (OL) or coarse (Google).** Open Library Work subjects: 10 of 14, mixed with tags like `nyt:…`, `collectionID:…`, `series:…`. Edition subjects: 0 of 14. Google (legacy feed): 9 of 22, all of them one generic category ("Fiction", "Juvenile Fiction", "Young Adult Fiction").
- **Licensing and limits.** Open Library data is CC0 / public domain and may be kept. Google content may not be stored beyond its cache header, so any new field taken from Google has the same constraint as today's candidates. Open Library: 1 req/s anonymous, 3 req/s identified. Google needs an API key: keyless calls get **quota 0** (HTTP 429).

## Method

- **Sample.** 22 French-language ISBN-13s of romantasy/fantasy, 17 translated and 5 French originals (`isbns.txt` is reproduced below). 13 were found through Open Library search (`search.json?author=…&language=fre`) and 9 through Google search (legacy feed `q=<title> <author>`). Each ISBN in the table was confirmed by at least one source returning it as that title.
- **Open Library.** For each ISBN: `GET /isbn/{isbn}.json` (redirects to `/books/OL…M.json`), then the first Work (`/works/OL…W.json`, plus `/editions.json` for the size), then up to two author documents. Requests were spaced ≥400 ms apart and sent with an identifying User-Agent.
- **Google.** The v1 API (`/books/v1/volumes`, which the code uses) could not be called. Keyless calls return `429 RESOURCE_EXHAUSTED`, `quota_limit_value: "0"`, both for `volumes?q=isbn:` and for `volumes/{id}`. The key in the local `.env` is a placeholder (`API_KEY_INVALID`). Instead:
  - **Schema facts** come from the v1 discovery document: https://www.googleapis.com/discovery/v1/apis/books/v1/rest
  - **Observed facts** come from the legacy GData feed `https://books.google.com/books/feeds/volumes?q=isbn:{isbn}`. It works without a key and returns the same volume ids, `dc:creator`, `dc:format` ("N pages") and `dc:subject`. It is a **proxy**: it does not expose `seriesInfo`, and its page and subject values are assumed, not proven, to match v1 `pageCount` and `categories`.

## Sample and raw results

OL = Open Library. "Ed. authors" are the authors on the Edition, the field the code reads today. "W pos" is the structured series position on the Work. G pages are from the legacy feed (0 = missing).

| ISBN          | Title (FR edition)                         | Found via | OL  | OL pages | G pages | Ed. authors (OL)                          | OL Work (editions)   | W pos | G subject           |
| ------------- | ------------------------------------------ | --------- | --- | -------- | ------- | ----------------------------------------- | -------------------- | ----- | ------------------- |
| 9782755673081 | Fourth Wing (Hugo)                         | G         | –   | –        | 631     | –                                         | –                    | –     | Fiction             |
| 9782755681505 | Iron Flame (Hugo Poche)                    | OL        | ✓   | 1338 ⚠   | 0       | **none**                                  | Iron Flame (14)      | 2     | –                   |
| 9782755673104 | Onyx Storm (Hugo)                          | G         | –   | –        | 766     | –                                         | –                    | –     | Fiction             |
| 9782732487595 | Un palais d'épines et de roses (collector) | OL        | ✓   | 528      | 524     | Maas + **Lindsey Leavitt + Robin Mellom** | ACOTAR (38)          | 1     | –                   |
| 9791040127888 | ACOTAR T1 (La Martinière reissue)          | G         | –   | –        | 403     | –                                         | –                    | –     | Fiction             |
| 9782732485218 | Un palais de colère et de brume            | OL        | ✓   | 720      | 718     | Maas                                      | ACOMAF (31)          | 2     | –                   |
| 9782732490762 | Un palais de glace et de lumière (novella) | OL        | ✓   | 336      | 333     | **none**                                  | ACOFAS (27)          | 4     | –                   |
| 9782732498775 | Un palais de flammes d'argent              | OL        | ✓   | 816      | 814     | Maas + Descombey (transl.)                | ACOSF (19)           | 5     | –                   |
| 9782732456034 | Keleana. L'Assassineuse                    | OL        | ✓   | –        | 507     | **"Sarah J"** (OL10924595A)               | Throne of Glass (31) | 1     | Juvenile Fiction    |
| 9791040119326 | Keleana T7 Le royaume de cendres           | G         | –   | –        | 1014    | –                                         | –                    | –     | Juvenile Fiction    |
| 9782290253175 | Le prieuré de l'oranger (partie 1)         | OL        | ✓   | 608      | 0       | Shannon + Kuntzer + Bernet (transl.)      | own FR Work (2)      | –     | –                   |
| 9782290397336 | Un jour de nuit tombée T1                  | G         | –   | –        | 0       | –                                         | –                    | –     | –                   |
| 9782070653768 | Les fiancés de l'hiver (FR original)       | OL        | ✓   | –        | 528     | **"Christelle Dablos"** (dup.)            | own (6)              | –     | –                   |
| 9782075081894 | La mémoire de Babel (FR original)          | OL        | ✓   | 496      | 482     | Dabos                                     | own (4)              | –     | –                   |
| 9782700263510 | Le prince cruel                            | G         | –   | –        | 503     | –                                         | –                    | –     | Young Adult Fiction |
| 9782700264180 | Le roi maléfique                           | G         | –   | –        | 462     | –                                         | –                    | –     | Young Adult Fiction |
| 9782700278811 | Comment le prince Cardan… (novella)        | OL        | ✓   | 192      | 0       | **none**                                  | own FR Work (1)      | –     | –                   |
| 9782378761585 | Le sang et la cendre                       | G         | ✓   | 663      | 663     | Armentrout + Tasson (transl.)             | own FR Work (1)      | –     | –                   |
| 9782016265376 | Six of Crows T1                            | OL        | ✓   | 576      | 576     | Bardugo + Riveline (transl.)              | Six of Crows (37)    | 1     | –                   |
| 9782013193146 | Red Queen                                  | OL        | ✓   | 448      | 447     | Aveyard + Delarbre (transl.)              | Red Queen (35)       | 1     | –                   |
| 9782700231700 | La quête d'Ewilan T1 (FR original)         | OL        | ✓   | –        | 281     | Bottero                                   | own (1)              | –     | Adventure stories   |
| 9782378763596 | Babel (De Saxus, ebook)                    | G         | –   | –        | 853     | –                                         | –                    | –     | Fiction             |

⚠ The Hugo Poche Iron Flame comes from a BnF MARC import (`identifiers.bnf: cb48671247h`). 1338 is an outlier and is unverified.

## Coverage numbers

| Measure                                                     | Open Library             | Google (legacy feed proxy)                             |
| ----------------------------------------------------------- | ------------------------ | ------------------------------------------------------ |
| ISBN found, whole sample                                    | 14/22                    | 22/22                                                  |
| ISBN found, **discovered via the other source** (fair test) | **1/9**                  | **13/13**                                              |
| Page count present                                          | 11/14 found (11/22)      | 18/22 non-zero                                         |
| Page count, either source                                   | 21/22                    |                                                        |
| Structured series + position                                | 8/14 found (Work level)  | not observable (v1 only)                               |
| Free-text series on Edition                                 | 8/14                     | — (series/tome appears in title/subtitle text in 7/22) |
| Subjects                                                    | Work 10/14, Edition 0/14 | 9/22, one generic category each                        |
| Edition authors correct and complete                        | 3/14                     | 19/22 (3 add a translator or a truncated name)         |
| Work authors correct                                        | 13/14                    | n/a (no Work concept)                                  |
| `translated_from` / `translation_of` set                    | 7/14                     | —                                                      |

## Authors

### Open Library

- **What the code reads.** `open_library.rs` takes the Edition's `authors[].key` (first 3), fetches `/authors/OL…A.json` and keeps `name`.
- **Problems on the Edition in this sample.**
  - Translators as authors in 6 of 14: Descombey, Kuntzer, Bernet, Tasson, Riveline, Delarbre. Open Library also puts translators in `contributions` / `contributors` with `role: "Translator"` (3 of 14), but not consistently.
  - Unrelated people: ACOTAR FR lists Lindsey Leavitt and Robin Mellom, a bad Amazon import (`source_records: amazon:2732487597`).
  - Duplicate or bad author records: `OL10924595A` "Sarah J" (Keleana), and `OL7553734A` "Christelle Dablos" next to the real `OL7541591A` "Christelle Dabos".
  - No authors at all in 3 of 14: Iron Flame, ACOFAS, Cardan novella. The code then returns an empty author list.
- **The Work level is cleaner.** `works/OL…W.json` → `authors[].author.key` was right in 13 of 14. The exception is Le sang et la cendre, whose orphan FR Work also lists the translator.
- **The author record** (`/authors/OL…A.json`) has:
  - `name`, `personal_name`, `alternate_names[]`. Maas has 13 variants, including Cyrillic and Japanese forms and junk like "SARAH J. MAAS, SARAH J. MAAS, SARAH J. MAAS".
  - `remote_ids`: `wikidata`, `isni`, `viaf`, `goodreads`, `lc_naf`, `bookbrainz`, `storygraph`, `amazon`, `inventaire`…
  - Major authors in the sample had Wikidata + ISNI (Maas, Shannon, Bardugo, Aveyard, Armentrout, Bottero, Black). Dabos's record had no `remote_ids`.
  - Search returns the same aliases as `author_alternative_name`.
- **Stability.** `OL…A` keys are stable identifiers, but Open Library merges duplicates. A merged key redirects; the merge is assumed, not tested here. Two records for one person (Dablos/Dabos) means an Open Library id is not a unique identity for a person. Matching on `remote_ids.wikidata` / `isni` is the dependable cross-check.

### Google Books

- `volumeInfo.authors` is `string[]`: "The names of the authors and/or editors for this volume" (discovery doc). There is **no author id**.
- Observed problems in the legacy feed: the translator is listed as a creator (Leslie Damant-Jeandel on both Rageot Holly Black titles), name forms vary ("Sarah-J Maas", "Jennifer-L Armentrout"), and there are truncated duplicates ("Sarah J" + "Sarah J. Maas").

## Series and position

### Open Library

- **The structured model is new** (series records created 2026-03/04, e.g. `/series/OL327003L.json`).
  - **Work** → `series: [{ series: { key: "/series/OL327003L" }, position: "2" }]`
  - **Series record** → `{ name, description, seed_count }`
  - **Members** → `/series/{id}/seeds.json` lists the member Works (no positions)
  - **Search** exposes `series_key`, `series_name`, `series_position` on Works, and supports `q=series_key:OL331363L`.
- **Sparse.** Only 4,545 Works in the whole catalogue have `series_name` (`search.json?q=series_name:*`, numFound 4545).
  - In the sample: 8 of 14 found, all English-original Works (Empyrean, ACOTAR, Throne of Glass, Six of Crows, Red Queen).
  - Nothing for French-original series. La Passe-Miroir appears only as a subject tag `series:La_passe-miroir`. Ewilan has nothing structured.
  - Nothing for the Cardan novella. ToG's prequel _The Assassin's Blade_ is not in the ToG series (positions 1–7 only).
- **Position is a free string** in practice: `"0.5"` (The Witcher, Artemis Fowl), `"3.5"` (Caraval novella), `"1-4"` (ACOTAR omnibus), `"1.5, 3.5"` (Splintered). 11 Works match `series_position:*.5`.
  - ACOFAS (usually numbered 3.5 / 3.1) is `"4"` and ACOSF is `"5"`: publication order, not the fan numbering.
- **The Edition-level `series` is free text** in the local edition's language and contradicts the Work: ACOSF FR says "Un Palais d'épines et de roses T4", while the Work says position 5. Other values: "Six of Crows, 1", "Red Queen, 1", "Le peuple de l'air", "La Quête d'Ewilan".
- **French splits break 1:1 numbering.**
  - _Le Prieuré de l'Oranger_ is published in two French volumes. Partie I sits in its own FR Work (`OL20793353W`); Partie II sits under the English Work (`OL20157354W`).
  - _Keleana T4_ is split into two parts (Google: 9782732495323 / 9782732497297).
  - So French "tome N" ≠ original series position.

### Google Books

- **Schema** (discovery doc `Volumeseriesinfo`):
  - `seriesInfo.bookDisplayNumber` (string): "This should be used only for display purposes and the actual sequence should be inferred from the below orderNumber"
  - `seriesInfo.shortSeriesBookTitle`
  - `seriesInfo.volumeSeries[]`, each with `seriesId`, `orderNumber` (**int32**), `seriesBookType` ("Single Issue, Collection Edition, etc."), `issue[]`
  - There is also a `series.get` / `series.membership.get` resource.
  - `seriesInfo` is not in the public reference page (https://developers.google.com/books/docs/v1/reference/volumes), only in the discovery doc.
- **Coverage for this sample: unknown.** v1 could not be called (see Method).
- In the legacy feed the tome number often sits in the title/subtitle text: "The Empyrean Tome 1", "Keleana tome 7", "ACOTAR - Tome 1", "Première partie" (7 of 22).

## Works (grouping Editions)

- **Open Library.** Every Edition has `works[]`, usually one.
  - Big translated titles are grouped under the English Work: ACOTAR 38 editions, Six of Crows 37, Red Queen 35, Throne of Glass 31, Iron Flame 14. These Editions carry `translation_of` (original title) and `translated_from` (`/languages/eng`) in 7 of 14.
  - Others are **orphan FR Works** with 1–2 editions: Le Prieuré partie 1, Le sang et la cendre, the Cardan novella, Ewilan T1. They are not linked to the original.
  - French-original Works (Passe-Miroir) group only their FR editions (4–6).
  - So "same Work" is reliable when present, and missing grouping is common.
- **Google Books.** There is no Work concept: one volume id per Edition. Example: Keleana L'Assassineuse `cvbinQEACAAJ`, while the English edition is a different volume. Grouping would need title/author matching.

## Page count

- **Open Library Edition**
  - `number_of_pages` (int): 11 of 14.
  - `pagination` (free text): occasionally present, and can disagree. ACOSF FR has `number_of_pages: 816` but `pagination: "1 vol. (736 p.)"`; La mémoire de Babel has 496 vs "485p.".
- **Open Library Work/search**
  - `number_of_pages_median` is the median over all editions in all languages. ACOFAS: 259 vs 336 for the FR Edition. **Not usable for a specific Edition.**
- **Google (legacy feed)**
  - "N pages" non-zero in 18 of 22. "0 pages" in 4 of 22 means missing.
  - Discovery doc: `pageCount` = "Total number of pages as per publisher metadata"; `printedPageCount` = "Total number of printed pages in generated pdf representation".
- **Agreement where both exist (8 ISBNs):** 528/524, 720/718, 336/333, 816/814, 496/482, 663/663, 576/576, 448/447. Within 4 pages except one (14).
- **Union coverage: 21 of 22.** Only _Un jour de nuit tombée T1_ has no page count anywhere.
- The ebook (Babel, De Saxus) has a Google page count (853), presumably the print equivalent.

## Subjects / genres

- **Open Library.**
  - Edition `subjects`: 0 of 14.
  - Work `subjects`: 10 of 14, from 1 to 47 strings, freely mixed: LCSH-like terms ("Fairies", "Courts and courtiers"), BISAC-like terms ("Fiction, fantasy, epic"), multilingual ("Ungdomslitteratur"), and machine tags (`nyt:combined-print-and-e-book-fiction=2023-11-26`, `collectionID:EanesChallenge`, `series:A_Court_of_Thorns_and_Roses`).
  - No controlled genre field.
- **Google.**
  - `categories[]` and `mainCategory` ("the category from the categories list … that has the highest weight").
  - Observed (legacy feed): 9 of 22, each a single coarse BISAC top level: Fiction, Juvenile Fiction, Young Adult Fiction, Adventure stories.
  - Nothing at the level of "romantasy" or even "fantasy".
- Neither source maps onto Shelf's Admin-curated **Tags**. At best they would feed suggestions.

## What the lookup code fetched on 2026-12-21

- **Open Library** (`apps/api/src/lookup/open_library.rs`)
  - Calls `GET isbn/{isbn13}.json`, then up to `MAX_AUTHORS = 3` author documents in parallel.
  - Reads: `title`, Edition `authors[].key` → author `name`, `publish_date` → year, `languages[0]`, first positive `covers[]` id → `covers.openlibrary.org/b/id/{id}-L.jpg`.
  - **Not read:** `works`, `number_of_pages`, `series`, `subjects`, `translated_from` / `translation_of`, `contributions`, `identifiers`, author `remote_ids` / `alternate_names`.
  - Format is always `Physical`.
  - Documents are held in memory for at most 10 min (`MAX_HOLD`).
- **Google** (`apps/api/src/lookup/google_books.rs`)
  - Calls `GET volumes?q=isbn:{isbn}&maxResults=5&key=…` and keeps the first volume whose `industryIdentifiers` contain this exact ISBN-13.
  - Reads: `title`, `authors` (first 3), `publishedDate` → year, `language` (2→3 letters), `imageLinks.thumbnail`.
  - **Not read:** `pageCount`, `categories`, `seriesInfo`, volume `id`, `subtitle`.
  - Hits are held only for the `Cache-Control: max-age` time, until the User confirms (`mod.rs`, "Google's terms forbid permanent copies").
- **Order:** shared Edition → User's manual Edition → miss table (7 days) → Open Library → Google.
- **Spacing:** `PROVIDER_MIN_INTERVAL_MS` = 350 ms (≈2.9 req/s), timeout 4 s, overall deadline ~8 s.
  - One Open Library lookup is already 1 + up to 3 calls.
  - Reading Work authors and series adds at least one call: the Work fetch, plus a series fetch if the name is wanted. A series name needs `/series/{key}.json`, or one search call (`search.json?q=key:/works/…&fields=series_name,series_position,author_key,author_name`) that returns Work authors, series and aliases at once.

## Rate limits and licensing

- **Open Library**
  - **Limits:** "1 request per second" unidentified, "3 requests per second" with a User-Agent naming the app and a contact email. The page also says "Please do not use our APIs to bulk download metadata"; use the monthly dumps instead. Source: https://openlibrary.org/developers/api. The code already sends `shelf-api (<contact email>)`.
  - **License:** the catalogue comes from "libraries who dedicated their data into the public domain", and contributions are given under the "CC0 1.0 Universal license". Source: https://openlibrary.org/help/faq/using. Storing Open Library metadata permanently in Shelf is fine.
- **Google Books**
  - **Key:** "A request that does not provide an OAuth 2.0 token must send an API key" (https://developers.google.com/books/docs/v1/using).
  - **Quota:** observed 2026-12-21: keyless calls are refused with `429`, `quota_limit: defaultPerDayPerProject`, `quota_limit_value: "0"`. The docs state no per-day number for keyed projects.
  - **Terms:** the Google APIs Terms §5e say you will not "Scrape, build databases, or otherwise create permanent copies of such content, or keep cached copies longer than permitted by the cache header" (https://developers.google.com/terms). The Books-specific terms (https://developers.google.com/books/terms) add: no charging users without permission, content removal on request, and telling users that submitted content may become public.
  - **Consequence:** any field taken from Google (page count, series, categories) can only be shown transiently. Shelf's confirm-then-save design is its answer to this rule, and the same reasoning applies to any new Google field. Whatever is saved must come from the User's confirmation or from Open Library.

## Open items

- **Rerun the 22 ISBNs against Google v1 with the production key.** Measure live `seriesInfo`, `pageCount` and `categories` coverage. The legacy-feed numbers above are a proxy.
- Iron Flame FR 1338 pages: unverified outlier.
- Not tested: whether a merged Open Library author key redirects, or how long Open Library takes to pick up new French releases.

## ISBN list

```
9782755673081 Fourth Wing FR (Hugo)
9782755681505 Iron Flame FR (Hugo Poche)
9782755673104 Onyx Storm FR (Hugo)
9782732487595 Un palais d'épines et de roses (DLM, collector)
9791040127888 ACOTAR T1 (La Martinière reissue)
9782732485218 Un palais de colère et de brume
9782732490762 Un palais de glace et de lumière (novella)
9782732498775 Un palais de flammes d'argent
9782732456034 Keleana. L'Assassineuse
9791040119326 Keleana T7 Le royaume de cendres
9782290253175 Le prieuré de l'oranger (partie 1)
9782290397336 Un jour de nuit tombée T1
9782070653768 Les fiancés de l'hiver
9782075081894 La mémoire de Babel
9782700263510 Le prince cruel
9782700264180 Le roi maléfique
9782700278811 Comment le prince Cardan en est venu à détester les histoires
9782378761585 Le sang et la cendre
9782016265376 Six of Crows T1 FR
9782013193146 Red Queen FR
9782700231700 La quête d'Ewilan T1
9782378763596 Babel (De Saxus, ebook)
```
