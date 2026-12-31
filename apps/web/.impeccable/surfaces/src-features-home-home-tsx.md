---
version: 1
slug: 'src-features-home-home-tsx'
primary_target: 'src/features/home/Home.tsx'
related_targets: []
---

# Home (issue #419)

Mode: operate. Audience: a member, often on a phone with a book in hand, logging where they are, checking the next Meeting, seeing their own reading.
Source of behaviour: the code, its tests and docs/pages/shared.md. Frame: #417. Out of scope: Proxy (#487), navigation.
Constraints: DESIGN.md world, WCAG 2.2 AA, fr and en, no drawers, no toasts.

## Decided with the maintainer (2026-12-29)

- Heading "Reading" (French copy in features/home/i18n); the navigation still says Home.
- A one-line Meeting mention at the top (date, your answer or "Answer") leads to the full block below the books.
- One equal card per book, two across on desktop, one per line on a phone. Meeting block and numbers after, side by side on desktop.
- Progress field always shown, prefilled and selected on focus; unit follows Format; audio takes hours and minutes.
- A logged or finished book keeps its place until you leave Home.
- Days only in the API: books logged the same day order by start date, then title.

## Decided with the maintainer (2026-12-31)

- One position field per card, also used to stop the timer; its button shows once the value changes.
- One row of buttons: the timer, then Finish, which moves to the menu while the timer runs. Stop is the filled button, running or paused.
- On a phone the field and the buttons span the card, under the cover.

## Direction contract

THESIS: The books open on your table, each ready to take a number; refuses the dashboard of widgets.
OWN-WORLD: Paper ground, card stock, cloth covers, Playfair titles, sage actions and progress.
STORY: See where you are, type the number, confirm; then the next Meeting and your two numbers.
FIRST VIEWPORT: Frame header; "Reading" heading with the Meeting line; cards of 88px cover, title, position, bar, field.
FORM: Two by two, position 3 of the ordered list, seed:541b6a514e16ffca.
FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
