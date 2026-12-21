---
status: accepted
---

# No Work entity: Series membership hangs off the Edition, and the same position means the same tome

**Context**: Shelf records the exact Editions people own. Series and translations raise the question of whether to add a **Work** (all Editions of one book, across languages), as Open Library does. Open Library's Works are unreliable for French books (orphan single-Edition Works are common), Google has no Work at all, and French splits (a tome published in two parts) mean French tome N is not always original tome N.

**Decision**: There is no Work. An Edition belongs to Series directly, each membership with an optional decimal Series position and a label. Editions at the same position in the same Series count as the same tome, whatever their language, and the Series page groups them that way. Splits keep their own positions (4.1, 4.2 next to the original 4).

**Why**: Members already curate Series; deriving "same tome" from it adds no second structure to keep consistent. A curated Work would mean merging many orphan French Works by hand, for a group of 10 to 50 people.

**Consequences**: A collector's and a standard Edition each carry their own membership (a little duplication). Standalone books outside any Series have no translation link, and a split is not linked to its original. If Stats or "who owns this?" needs either, an explicit Work is the way back in (tracked as fog on the backend-features map, #69).
