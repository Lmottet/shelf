---
status: accepted
---

# French ISBN lookup also asks the BnF

**Context**: The club scans almost only French books, and Open Library lacks many of them. On 31
French ISBNs that at least one source knew, Open Library had 20, Google Books 28 and the BnF (the
French national library) 23, among them 9 of the 11 Open Library lacked. The BnF also states each
contributor's role, so a translator can be told from a writer.

**Decision** (amends ADR 0012's source order):

- A French ISBN is an ISBN-13 starting with 978-2 or 979-10. Only those are sent to the BnF; it
  knew none of 60 non-French ISBNs tried. Other ISBNs are looked up as before.
- For a French ISBN, Open Library and the BnF (SRU, UNIMARC records) are asked at the same time,
  and their answers combined when both have the book. A book only one of them has is saved at once
  from its answer, with source `open_library` or `bnf`. Google Books is asked only when neither
  has the book.
- Combined, the title and page count are the BnF's (the page count Open Library's when the BnF has
  none), as are the publication year and language when it has them. The cover is Open Library's,
  and the source is `open_library`.
- Lookup waits for both until the 8 s deadline, less the time to save. The BnF, often slower, does
  not share the other providers' per-call timeout. When Open Library has not the book, the BnF only
  has until three quarters of the deadline, which leaves time to ask Google Books. A source that
  fails or is too slow leaves the other's answer as it is; nothing fills the gaps later.
- A miss is remembered only when every source asked does not know the ISBN. A diagnostic, a 404
  or anything else that is not a search result is a failure, never a miss.
- A BnF book's Authors are its writers, or its illustrators when it lists none, matched or created
  by name. A contributor whose role is not said (common in recent records) counts as a writer.
- When Open Library has the book too, its Authors are kept, so that they keep matching by their
  Open Library ids, less those the BnF names only as something else (a translator, say). With none
  left, or none named by Open Library, the BnF's are used; when it has none either, Open Library's
  are all kept. A contributor whose role is not said
  never removes anyone.

**One rule for names**: the BnF writes first names in full where others write initials. Two names
may be one person's when they end with the same surname, their first names match, and the names
between match in order, ignoring case, accents, dots and hyphens. Names match when equal or when
one is the initial of the other. An initial after the first name that only one side writes is left
out ("Ursula Le Guin" is "Ursula K. Le Guin"). It serves to remove non-writers and, when a lookup
used BnF data and no id or exact name matches, to find the Author already in Shelf. The rule is
loose ("J. Smith" may be John or Jane), so it never picks one of several: several Authors matching
by this rule give a new one. Several Authors of the very name (as the database's `match_key` sees it) are not ambiguous in
this way: the oldest is joined rather than adding one more.

A lookup without BnF data (non-French ISBNs, Google Books, Open Library answering alone) matches
Authors by id and exact name only, as before. So a later English scan can duplicate an Author the
BnF spelled in full; an Admin merges the two.

**Series**: Open Library's come first, so that French and English Editions share a Series. When
it gives none, the BnF's link to a series record (field 461) places the Edition, its number as the
Series position. The collection fields (225, 410), which mix publisher collections with series,
are never read. When Shelf needs the name of a series Open Library lists and cannot read it, and no
other one is usable, the BnF's link is used instead.

A BnF series has no Open Library key, so it joins the Series bearing its name, ignoring case,
accents and spaces. With none, one is created; with several, the oldest is joined, as for Authors.
Open Library's series are still matched by key alone, so a later English scan can duplicate a Series the BnF's link created; an Admin merges the two. A merge does not
remember names: after merging a BnF spelling into a Series named otherwise, the next French scan
creates that spelling again.

**Licence**: the BnF publishes its catalogue data under the
[Licence Ouverte](https://www.bnf.fr/fr/conditions-de-reutilisations-des-donnees-de-la-bnf), so
Shelf may keep it, on the condition that it names the source and the date the data was retrieved.
An Edition using BnF data stores that date (`bnf_retrieved_on`), and the book page shows
"Source : BnF" with it.

**No LLM yet**: a model checking or completing records would cost money or a new account and could
invent facts. What is still wrong once the BnF is in gets measured first.

**Consequences**: a French scan can take as long as the slower of the two, up to the deadline, and
one the BnF takes longer over goes without it. Editions already saved are not looked up again.

## How to evaluate this yourself

- Call `https://catalogue.bnf.fr/api/SRU?version=1.2&operation=searchRetrieve&query=bib.fuzzyISBN%20adj%20%22<isbn>%22`
  with French ISBNs from your own shelves. `bib.fuzzyISBN`, not `bib.isbn`, also finds books
  catalogued under an ISBN-10.
- Tests answer for the BnF with wiremock and captured records, so try a real lookup after changing
  the parser.
