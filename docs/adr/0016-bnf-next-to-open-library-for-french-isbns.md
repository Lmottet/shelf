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
- For a French ISBN, Open Library and the BnF (SRU, UNIMARC records) are asked at the same time.
  An Open Library hit is taken at once, as before. Otherwise a BnF hit is saved at once, with
  source `bnf`. Google Books is asked only when neither has the book.
- The BnF does not share the other providers' per-call timeout, being often slower: it has until
  three quarters of the 8 s deadline, which leaves time to save its book or to ask Google Books.
- A miss is remembered only when every source asked does not know the ISBN. A diagnostic, a 404
  or anything else that is not a search result is a failure, never a miss.
- A BnF book's Authors are its writers, or its illustrators when it lists none, matched or created
  by name. A contributor whose role is not said (common in recent records) counts as a writer. A
  name several Authors bear gets a new Author, which an Admin can merge.

**Licence**: the BnF publishes its catalogue data under the
[Licence Ouverte](https://www.bnf.fr/fr/conditions-de-reutilisations-des-donnees-de-la-bnf), so
Shelf may keep it, on the condition that it names the source and the date the data was retrieved.
An Edition using BnF data stores that date (`bnf_retrieved_on`), and the book page shows
"Source : BnF" with it.

**No LLM yet**: a model checking or completing records would cost money or a new account and could
invent facts. What is still wrong once the BnF is in gets measured first.

**Consequences**: a French scan Open Library misses can wait for the BnF for several seconds, and
one the BnF takes longer over goes without it. Editions already saved are not looked up again.

## How to evaluate this yourself

- Call `https://catalogue.bnf.fr/api/SRU?version=1.2&operation=searchRetrieve&query=bib.fuzzyISBN%20adj%20%22<isbn>%22`
  with French ISBNs from your own shelves. `bib.fuzzyISBN`, not `bib.isbn`, also finds books
  catalogued under an ISBN-10.
- Tests answer for the BnF with wiremock and captured records, so try a real lookup after changing
  the parser.
