# Profile (`/profile`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Your name and language, the devices you're signed in on, and the way into Admin mode.

## How people reach it

The user menu.

## Data, ranked

1. Your display name, with the Google account's email beside it (read only), so you know which
   account you're on.
2. Language.
3. For Admins: the way into Admin mode.
4. Sessions: for each, web or phone, when it was last used (up to an hour behind), when it started,
   and which one is this one. This one comes first, then the most recently used. Two browsers look
   alike, which is accepted.
5. The linked Discord account, by name. When none is linked: how to link one, with `/link` on
   Discord.
6. A link to the privacy policy.

The page has no sharing setting (principle 7) and nothing about leaving Shelf, which the privacy
policy covers.

## Actions

- Change the display name (saved with a button).
- Change the language (saved at once). This is where the switcher lives for members.
- Enter Admin mode.
- Unlink Discord, without confirmation: linking again restores it. `/unlink` on Discord does the
  same.
- Sign out another Session.
- Sign out of this one.
- Sign out everywhere, this one included.

None of the sign-outs asks for confirmation: nothing typed or recorded is lost.

## States

- **Refused name** (empty, too long, control characters, taken): said under the field.
- **Sessions** load and fail on their own; the rest of the page keeps working.
- **Discord link** loads and fails on its own too; a link already removed simply shows as none.
- There is always at least one Session, so the list is never empty.
- A Session that was already gone when you sign it out simply leaves the list.

## In the address

Nothing.

## Endpoints

- `GET /me`, `PATCH /me`.
- `GET /me/sessions`, `DELETE /me/sessions/{id}`.
- `POST /auth/logout`, `POST /auth/logout-all`.
- `GET /me/discord-link`, `DELETE /me/discord-link`.
