# Google Books fixtures

These are HAND-WRITTEN, not captured. The volumes API needs an API key and none
was available when they were written, so they follow the documented shape of
`GET /books/v1/volumes?q=isbn:{isbn}` (https://developers.google.com/books/docs/v1/using):
`kind`, `totalItems`, `items[].volumeInfo` with `title`, `authors`,
`publishedDate`, `industryIdentifiers`, `language` (ISO 639-1, two letters) and
`imageLinks` (http `books.google.com` URLs). A query with no match answers 200
with `totalItems: 0` and no `items`. Replace with captured samples (and note the
capture date) once a key is at hand.

A capture was tried on 2026-12-24 (for `volumeInfo.pageCount`) and failed: the
key at hand was refused (400 `API_KEY_INVALID`) and a keyless call was over
quota (429). `pageCount` is still as documented, not observed.
