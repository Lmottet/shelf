---
status: accepted (source order amended by ADR 0016)
---

# ISBN lookup: Open Library, then Google Books, then a manual Edition

**Context**: Scanning a barcode should find the book. The free sources differ in coverage and in
what they allow us to keep.

**Decision**:

- The apps never call a provider: they call an authenticated lookup, and a confirm step for Google
  hits. Only ISBN-13 is stored (an ISBN-10 is
  converted), and bad input is refused before any call.
- Order: shared Edition, then the User's own manual Edition, then the recent-miss table, then Open
  Library, then Google Books.
- An **Open Library** hit (free, no key) is saved at once as a shared Edition. Authors come from its
  Work, falling back to the edition record (#81).
- A **Google Books** hit (keyed) is not saved: its terms forbid permanent copies of its data. It is
  held in memory for at most 10 minutes and saved when the User confirms it. The client sends only
  the ISBN, never Edition fields.
- A lookup that runs answers 200 with `found`, `candidate` (Google, to confirm), `not_found` or
  `unavailable`, within an 8 s deadline. A provider failure is never a 500: confirm answers 502.
- A miss on both is remembered for 7 days; "try again" skips it.
- Calls to a provider are spaced 350 ms apart, and simultaneous scans of one new ISBN share one
  round of calls. `apps/api/src/lookup/` owns all of this.
- Lookup never changes a Library. A manual Edition's ISBN is the catalogue's, like any other
  (ADR 0014).
- Covers are stored as URLs, not images. An Admin's correction sets `admin_locked` so that a later
  refresh cannot undo it; no refresh exists yet.

**Why**: it costs nothing, keeps what may be kept, and a synchronous answer needs no job runner,
which the free hosting does not have (ADR 0009).

**Considered**: asynchronous lookup with polling (add it only if real scans feel slow); the legacy
Open Library `api/books` endpoint; Open Library's cover-by-ISBN URL (tightly rate limited, so the URL
is built from the cover id); ISBNdb, Hardcover, WorldCat and the Library of Congress (terms or
coverage unconfirmed or too limited).

**Consequences**: spacing, held hits and locks live in memory, so they assume one instance and reset
on restart. A Google hit not confirmed in time is fetched again.

## How to evaluate this yourself

- Call `https://openlibrary.org/isbn/<isbn>.json` and Google Books `volumes?q=isbn:<isbn>` with
  ISBNs from your own shelves, and compare coverage, speed and cover quality.
- Read each provider's current terms and quotas. Open Library asks for a contact email in the
  `User-Agent` (`OPEN_LIBRARY_CONTACT_EMAIL`); Google Books needs `GOOGLE_BOOKS_API_KEY` and
  restricts caching.
- Tests answer for both providers with wiremock. They prove our code, not the providers, so try a
  real lookup after changing a provider.
