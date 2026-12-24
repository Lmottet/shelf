# Google Books fixtures

Captured on 2026-12-24 from `GET /books/v1/volumes?q=isbn:{isbn}` with a real
API key: `volumes_fantastic_mr_fox.json` (ISBN 9780140328721) and `volumes_empty.json`
(an ISBN Google does not know).

Trimmed before committing: `description`, `searchInfo`, `saleInfo` and
`accessInfo` (the publisher's text and the caller's country), and the country
domain of `previewLink` and `infoLink`. Nothing the code reads was changed.
`volumeInfo.pageCount` is a number; other volumes answer `0` for unknown.
