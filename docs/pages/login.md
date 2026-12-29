# Sign-in (`/login`)

Shared rules are in [`shared.md`](shared.md). Outside the app's frame: no navigation and no account
menu.

## Purpose

Let an invited person sign in with Google, and say what to try when that didn't work.

## How people reach it

- Opening any members' page while signed out; they come back to that page afterwards.
- Signing out, or a Session that ends.
- The public blog and the Google round trip, when sign-in fails.

Someone already signed in is sent to Home.

## Data, ranked

1. "Sign in" (it goes to Google).
2. After a failed attempt, why it failed.
3. The app's name and one line saying what signing in gets you.
4. A link to the privacy policy (`/privacy`).
5. The language switcher, since this may be a first visit.

Copy addresses nobody as "tu" or "vous" (principle 1).

Proxy sits large over the name. On a short screen he gives up size, then leaves, before the button
would have to be scrolled to.

## Actions

- Sign in, with Google.
- Switch the language.
- Open the privacy policy.

## States

- **Loading:** the page shows at once, without waiting to learn whether someone is signed in, and
  without the "can't reach Hexbound" screen.
- **Refused:** the API gives one answer whatever the cause (not invited, cancelled at Google, an
  attempt that expired), so the message is one too: it didn't work, Hexbound is by invitation, use the
  Google account that was invited or ask the person who invited you. It says nothing about a
  particular email.
- **Google unavailable:** says so and suggests trying again in a moment.

## After signing in

A User with no display name goes to [`/display-name`](display-name.md). Everyone else goes to the
page they first asked for, or Home.

## In the address

- `redirect`: where to go once signed in, a path on this site only.
- `error`: `1` (refused) or `unavailable`, set by the API.

## Endpoints

- `GET /me`, to move on someone already signed in.
- `GET /auth/google/start?redirect=…`, a plain link; the API sends the browser back.
