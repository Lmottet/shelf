# Expo Push Service fixtures

Taken from the documentation, **not captured from a live response**: the JSON
examples of
<https://docs.expo.dev/push-notifications/sending-notifications/> (source
`docs/pages/push-notifications/sending-notifications.mdx` in `expo/expo`), read
on 2026-12-24.

- `tickets_ok.json`, `tickets_device_not_registered.json`: the answers of
  `push/send`.
- `receipts_ok.json`: an answer of `push/getReceipts` (the comment in the
  example removed). An id with no receipt yet is absent.
- `receipts_device_not_registered.json`: **assembled**, since the page shows no
  failed receipt: its "Push receipt response format" filled with the error of
  the ticket example.
