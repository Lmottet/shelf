# Choosing a name (`/display-name`)

Shared rules are in [`shared.md`](shared.md). Outside the app's frame: no navigation and no "Add",
but the header's account menu.

## Purpose

Get the name other members will see, once, before anything else.

## How people reach it

Only by being sent there: a signed-in User with no display name who opens any members' page. A User
who has a name is sent to Home.

## Data, ranked

1. The name field, filled in with the Google name when there is one.
2. One line saying the group will see this name. Nothing about what else the group sees.
3. In the account menu: who you're signed in as (Google name and email).
4. The language switcher.

## Actions

- Save the name and continue. The language on screen is saved with it.
- Sign out, from the account menu, for someone who picked the wrong Google account. The menu offers
  nothing else: there is no Profile to open before there is a name.
- Switch the language.

## States

- **Refused name** (empty, over 40 characters, control characters, taken): said under the field.
- **Other failures:** by the button, keeping what was typed.

## After saving

The page they first asked for, or Home. That is the whole first visit: there is no sharing
question (principle 7).

## In the address

Nothing.

## Endpoints

- `GET /me` (`google_name`, `email`, `display_name`).
- `PATCH /me` with `display_name` and `language`.
- `POST /auth/logout`.
