---
name: Hexbound
description: A closed reading group's shared Library, set like a warm reading room.
colors:
  paper: '#faf7f2'
  card-stock: '#fffdf9'
  linen: '#f1ebe1'
  walnut-ink: '#2c221e'
  faded-ink: '#6e5e55'
  binding-sage: '#55705a'
  binding-sage-pressed: '#48604a'
  sage-wash: '#e4e7dc'
  sage-wash-ink: '#48604a'
  terracotta: '#a04d35'
  terracotta-wash: '#f3e0d5'
  terracotta-wash-ink: '#8e4430'
  crimson: '#a3243f'
  rule: '#e5dccf'
  field-edge: '#958376'
  shelf-wood: '#6d503a'
  shelf-wood-edge: '#4a362c'
  lamplight-ground: '#1c1613'
  lamplight-card: '#271f1b'
  lamplight-linen: '#332924'
  lamplight-ink: '#f1ebe1'
  lamplight-faded-ink: '#b5a597'
  lamplight-sage: '#8fb092'
  lamplight-sage-pressed: '#a6c3a8'
  lamplight-terracotta: '#e0896b'
  lamplight-crimson: '#f08aa0'
typography:
  page-heading:
    fontFamily: 'Playfair Display Variable, Georgia, serif'
    fontSize: '2.25rem'
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: '-0.025em'
  section-heading:
    fontFamily: 'Playfair Display Variable, Georgia, serif'
    fontSize: '1.5rem'
    fontWeight: 600
    lineHeight: 1.25
    letterSpacing: '-0.025em'
  book-title:
    fontFamily: 'Playfair Display Variable, Georgia, serif'
    fontSize: '1.125rem'
    fontWeight: 600
    lineHeight: 1.375
  title:
    fontFamily: 'Inter Variable, system-ui, sans-serif'
    fontSize: '1rem'
    fontWeight: 600
    lineHeight: 1.375
  body:
    fontFamily: 'Inter Variable, system-ui, sans-serif'
    fontSize: '1rem'
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: 'Inter Variable, system-ui, sans-serif'
    fontSize: '0.875rem'
    fontWeight: 500
    lineHeight: 1
  caption:
    fontFamily: 'Inter Variable, system-ui, sans-serif'
    fontSize: '0.75rem'
    fontWeight: 500
    lineHeight: 1.33
rounded:
  sm: '8px'
  md: '10px'
  lg: '12px'
  xl: '16px'
  card: '16px'
  pill: '9999px'
spacing:
  card-inset: '20px'
  page-gutter: '16px'
  page-gutter-wide: '24px'
components:
  button-primary:
    backgroundColor: '{colors.binding-sage}'
    textColor: '{colors.card-stock}'
    typography: '{typography.label}'
    rounded: '{rounded.lg}'
    height: '36px'
    padding: '8px 16px'
  button-primary-hover:
    backgroundColor: '{colors.binding-sage-pressed}'
    textColor: '{colors.card-stock}'
  button-highlight:
    backgroundColor: '{colors.terracotta}'
    textColor: '{colors.card-stock}'
    typography: '{typography.label}'
    rounded: '{rounded.lg}'
    height: '36px'
    padding: '8px 16px'
  button-outline:
    backgroundColor: '{colors.card-stock}'
    textColor: '{colors.walnut-ink}'
    typography: '{typography.label}'
    rounded: '{rounded.lg}'
    height: '36px'
    padding: '8px 16px'
  button-destructive:
    backgroundColor: '{colors.crimson}'
    textColor: '{colors.card-stock}'
    typography: '{typography.label}'
    rounded: '{rounded.lg}'
    height: '36px'
    padding: '8px 16px'
  input:
    backgroundColor: '{colors.card-stock}'
    textColor: '{colors.walnut-ink}'
    rounded: '{rounded.lg}'
    height: '36px'
    padding: '4px 12px'
  badge-neutral:
    backgroundColor: '{colors.linen}'
    textColor: '{colors.walnut-ink}'
    typography: '{typography.caption}'
    rounded: '{rounded.pill}'
    padding: '2px 10px'
  badge-primary:
    backgroundColor: '{colors.sage-wash}'
    textColor: '{colors.sage-wash-ink}'
    typography: '{typography.caption}'
    rounded: '{rounded.pill}'
    padding: '2px 10px'
  badge-highlight:
    backgroundColor: '{colors.terracotta-wash}'
    textColor: '{colors.terracotta-wash-ink}'
    typography: '{typography.caption}'
    rounded: '{rounded.pill}'
    padding: '2px 10px'
  card:
    backgroundColor: '{colors.card-stock}'
    textColor: '{colors.walnut-ink}'
    rounded: '{rounded.card}'
    padding: '{spacing.card-inset}'
---

# Design System: Hexbound

## Overview

**Creative North Star: "The Reading Room"**

Hexbound should feel like a friend's front room with a full bookcase: warm paper, walnut ink, cloth bindings faded to sage, one lamp of terracotta. It is a room for a small group that knows each other, not a shop and not a feed. The books are the colour in the room; the interface around them stays quiet, legible and familiar, so members can catalogue a pile of books in a few minutes and then browse each other's shelves at leisure.

There is one palette: work-heavy screens (Admin, tables, the ISBN queue) get density, not a different skin. Dark mode is the same room by lamplight, derived rather than inverted: walnut grounds, softened inks. No tracked uppercase labels, no emoji or glyphs as icons, no decorative motion.

**Key Characteristics:**

- Warm neutrals only; no grey, no pure black or white in either mode.
- One serif voice (Playfair Display) for page headings and book titles; Inter for everything you read in order to act.
- Covers are the imagery: real ones when the URL works, typeset placeholders in six deep cloth tones when it doesn't.
- Soft, downward, ink-tinted shadows; nothing glows but the lamp behind Proxy.
- Every text pair meets WCAG 2.2 AA (4.5:1) in both modes; field borders meet 3:1.

## Colors

A reading-room palette: paper and linen grounds, walnut ink, one cloth-binding green that does the work, and a terracotta kept for rare warmth. Source of truth: `packages/shared/src/tokens.css` (shared by web and mobile); the token each colour sits behind is in brackets.

### Primary

- **Binding Sage** (#55705a) [`primary`, `ring`]: primary actions, the current selection, focus rings, links. Deep enough to pass as text on paper, card and linen. Lamplight: #8fb092 with walnut-ink text on it.
- **Pressed Sage** (#48604a; lamplight #a6c3a8) [`primary-hover`]: hover and press on sage fills. Darker in light mode, lighter by lamplight, so the label keeps its contrast; a translucent `/90` sage would drop white text below 4.5:1.
- **Sage Wash** (#e4e7dc, ink #48604a) [`primary-soft`]: positive or current states in pills (Reading, Owned).

### Secondary

- **Terracotta** (#a04d35) [`highlight`]: the one warm note in a view, such as the Wishlist or a call to scan a book. Deep enough to pass AA under white text. Lamplight: #e0896b with walnut-ink text.
- **Terracotta Wash** (#f3e0d5, ink #8e4430) [`highlight-soft`]: the same note as a pill.

### Neutral

- **Paper** (#faf7f2) [`background`]: every page ground. Full pages may add the faint dot grid (`bg-paper`).
- **Card Stock** (#fffdf9) [`card`, `popover`]: cards, menus, form fields.
- **Linen** (#f1ebe1) [`secondary`, `muted`, `accent`]: the second neutral layer: segmented controls, toolbars, hover fills, neutral pills.
- **Walnut Ink** (#2c221e) [`foreground`]: all primary text.
- **Faded Ink** (#6e5e55) [`muted-foreground`]: secondary text; passes 4.5:1 on paper, card and linen.
- **Rule** (#e5dccf) [`border`]: dividers and card edges (decorative, not required to contrast).
- **Field Edge** (#958376) [`input`]: form field borders, at 3:1 so fields stay findable.
- **Crimson** (#a3243f) [`destructive`]: removal and errors, deliberately far from terracotta in hue.
- **Shelf Wood** (#6d503a to #4a362c) [`shelf`, `shelf-edge`]: the ledge under a row of covers and the shelf Proxy sits on, nothing else.
- **Cover tones** [`cover-1` to `cover-6`]: terracotta, forest, navy, burgundy, plum and walnut placeholders, each at 4.5:1 or more under the cover ink (#fffdf9).

### Named Rules

**The One Lamp Rule.** Terracotta appears at most once per view, as a fill or as text. If two things want it, neither gets it.

**The Shared Room Rule.** A colour exists only as a token in `tokens.css` and is mapped in both apps' `@theme inline`; the `theme.test.ts` guard in each app fails when a mapping is missing. Screens never use raw hex. Proxy's own colours are the exception: he is a picture, like a cover, and they stay in his drawing.

## Typography

**Display Font:** Playfair Display (Georgia fallback), a high-contrast book face with real italics for quotations.
**Body Font:** Inter (system-ui fallback), with `cv11` and `ss01` on the web for open forms and a straight-legged 1.

Web loads both as self-hosted variable fonts (Fontsource). Mobile loads one file per weight at runtime with `expo-font` (Inter 400/500/600, Playfair 500/600 and 400 italic). React Native chooses a face by family name, so mobile uses `font-sans`, `font-sans-medium`, `font-sans-semibold`, `font-serif`, `font-serif-medium` and `font-serif-italic`, never `font-medium` or `font-semibold`.

### Hierarchy

- **Page heading** (Playfair 600, 2.25rem, 1.15, -0.025em): one per page (`h1`, which defaults to the serif on the web). Narrow single-task pages (sign-in, display name, profile, not found) use `text-2xl`.
- **Section heading** (Playfair 600, 1.5rem, 1.25): a page's sections; add `font-serif` to the `h2` (it is not the default, so dialog titles stay in Inter).
- **Book title** (Playfair 600, 1.125rem, 1.375): a book's title wherever it is listed, except in the list beside a page, where the narrow column takes 0.875rem.
- **Title** (Inter 600, 1rem): card and dialog titles that are not books.
- **Body** (Inter 400, 1rem, 1.5; measure under 75ch): prose and descriptions.
- **Label** (Inter 500, 0.875rem): buttons, form labels, menu items.
- **Caption** (Inter 500, 0.75rem): pills and fine print. Figures are tabular wherever they line up (counts, ISBNs, tables).

**The Serif Is For Books Rule.** Playfair sets page headings, book titles and quotations, and nothing that is clicked, typed into or scanned: no serif buttons, labels, inputs, numbers or table cells.

## Layout

The window’s width decides layout; the pointer decides size. Under a finger, controls, menu rows, standalone links and tabs are at least 44px to press, and field text is 16px so that iOS does not zoom. Where that would push its neighbours apart, a target stays smaller: the title, author and Series links of the book shelf, author names listed in a sentence, and a hidden Tag.

A centred column (max 64rem on the web, `max-w-column`) with 16px gutters, 24px from `sm` up. Sections step apart by 40px and group their own content at 20px. Mobile screens sit inside the safe area with 24px insets. Layouts must survive French text about 25% longer than English: buttons and pills never truncate, rows wrap. A message saying there is nothing to show, under a page title or toolbar, keeps their left edge; only a screen that centres its own heading too (not found, a crash) centres it.

## Elevation & Depth

Lifted, gently: surfaces are tonal first (paper, linen, card stock) and shadows only confirm what floats. Shadows are tinted with walnut ink, never black, and always fall downward.

**Shadow Vocabulary** (web, `apps/web/src/index.css`):

- `shadow-xs` (`0 1px 2px rgb(44 34 30 / .06)`): buttons, inputs.
- `shadow-sm` (adds `0 2px 6px -2px / .08`): cards.
- `shadow-md` (`0 8px 20px -6px / .14`): raised menus.
- `shadow-lg` (`0 24px 48px -12px / .24`): dialogs.
- `shadow-cover`: a book standing on a shelf, cast left and down, with an inset light along the spine.

Mobile approximates these with `shadow-sm`/`shadow-md` in black at low opacity (Android elevation takes no tint). Small black and white overlays are allowed where they model light on an object: the cover's spine crease and inset lights, a hairline ring on covers in dark mode.

## Shapes

Softly bound: 12px is the base radius (`--radius`), with 8px and 10px for small controls, 16px for cards, and full pills for badges. A cover's place is 2:3; the book stands at its bottom left in the image's own shape, never cropped or stretched, with a tighter spine-side corner (3px) than the fore-edge (6px). Borders are 1px.

## Components

All live as owned code: web in `apps/web/src/components/ui/` (shadcn), mobile in `apps/mobile/src/components/ui/` (react-native-reusables). Variant names match across the two.

- **Button**: calm, solid, a 1px press. Variants `default` (sage, hovering and pressing to Pressed Sage), `highlight` (terracotta, the One Lamp), `secondary` (linen), `outline` (card stock with a rule border), `ghost`, `link`, `destructive` (crimson). Web 36px tall by default, 32px inside rows and cards of many, and at least 44px under a finger (a coarse pointer, whatever the window’s width), with fields and menu rows; the same radius at every size. A repeated action is quiet (`outline` or an icon), so that a page has at most one filled button per task. Focus: a solid 2px sage ring offset from the surface. Disabled: 50% opacity.
- **Input**: card stock with a field-edge border; on focus the border and a 1px ring turn sage; invalid turns both crimson, with the message in crimson text below.
- **Badge**: a quiet pill for Tags, Formats and Reading status: `neutral`, `primary`, `highlight`, `outline`, `solid`, `destructive`.
- **Card**: card stock, rule border, 16px radius, 20px inset, `shadow-sm`. Never nested.
- **Cover** (signature): a 2:3 book with spine crease and cover shadow, at `xs` (40px), `sm` (64px), `md` (96px), `lg` (144px) and `shelf` (96px, 144px from 640px). An image stands at the bottom left of that 2:3 place in its own shape, so a narrower one is slimmer and a wider one shorter; it is never cropped. Without a cover, or when the URL fails, a placeholder sets the title in Playfair (and the author from `md`) on a cloth tone chosen by `coverTone(seed)` from `@shelf/shared`, so a book keeps its colour on every screen and both apps. A title whose longest word would not fit a line steps down one or two sizes (`coverTitleStep`, measured for Playfair), so "Middlemarch" never reads "Middlemar / ch"; only a word too long even then wraps.
- **Shelf ledge**: a 12px walnut gradient under a row of covers, with its own short gradient drop below rather than a shadow token, for a visible depth (see `/specimen`).
- **Section tabs**: under the page heading, a row of label-size links on a rule line; the current one in walnut ink with a 2px sage underline. A count or short note sits beside the heading (`TitleNote`).
- **Book on a shelf**: a `shelf` cover on the ledge, then, left-aligned below, the book title, authors, Series links, pills and stars, progress, Tags and a Format other than paper, and one or two small buttons, right under the book's last line: they are not aligned across a row, so that a long title beside it never parts a button from its book. The grid fills as many columns as fit, three on a phone (two below 352px). Search, sort and filters stay stuck to the top; on a phone the sort is an icon beside the search and the filters have their own row, which wraps rather than scroll.
- **Book rows** (an Author, a Series): one column with hairlines; `card` cover, title, facts, and on the right (below on a phone) your mark or an outline Wishlist button. A Series adds a position gutter, books at one position stacked; a long printed label stands above them.
- **List beside a page**: from 1024px, an 18rem sticky column of `sm` covers with title, authors and status; the open one on sage wash. The way back to the list stands over it (below 1024px, alone over the page). A list draws its own `BesideEntry`s; `WithBeside` lays out the page.
- **Dialog**: `Dialog` for a short form, `AlertDialog` for a confirmation. Both sit in the middle, and under a finger near the top, clear of the keyboard; neither is taller than the screen (`components/ui/dialog-placement.ts`).
- **Proxy** (the mascot, web only; `capabilities/proxy-mascot`): a black cat sitting on a shelf, with a pool of lamplight behind him so that he stands out on both grounds. The white tuft on his chest always stays. He is a comfy visual, silent and delicately interactive, but not the voice: he breathes, blinks slowly and seldom, follows the pointer and lifts his head when clicked, and never reacts to what the app does. He is not a control: no pointer cursor, and a press leaves focus where it is. With reduced motion he keeps still; he is not printed. `small` below about 150px wide.
  - **On a signed-in page** (`FrameProxy`): from 1280px, fixed at the foot of the left margin, the page's own padding between him and the text (144px wide, a little less just above 1280px); below, at the end of the page, on the left (144px, 112px on a phone).
  - **Over sign-in and a wrong address** (`LargeProxy`): up to 272px, sized by the screen's height so that the page's action stays on it, and not shown under 30rem of height.
  - **Never two**: while the large one is on a page, the frame's is not. A thing missing from a page does not bring the large one.

The web specimen at `/specimen` (development builds only) shows every token and component in both modes and languages.

## Do's and Don'ts

### Do:

- **Do** take every colour from a token (`bg-primary`, `text-muted-foreground`); add a new one to `tokens.css` and both apps' `@theme inline` together.
- **Do** use `variant='highlight'` for at most one action per view.
- **Do** show a `Cover` placeholder as the normal state, and seed it with the Edition's id or ISBN.
- **Do** use lucide icons (web) at the button's 16px, stroke as drawn.
- **Do** write French copy with its typography: a narrow no-break space before `: ; ! ?` and inside guillemets « ». In code, use `NNBSP` from `@shelf/shared` (`\u{202f}` in Rust), so it shows; tests check the copy.

### Don't:

- **Don't** add uppercase tracked labels above headings; the heading carries the section.
- **Don't** use emoji or glyphs (✕, ✓) as icons.
- **Don't** bring back the slate/indigo admin look; Admin screens use this palette at higher density.
- **Don't** use the serif for buttons, labels, inputs, numbers or table cells.
- **Don't** use pure black, pure white or grey for surfaces or text; shadows are ink-tinted on the web, and black or white appears only as low-opacity light on an object (cover crease, mobile elevation) or as the scrim behind a dialog.
- **Don't** animate for decoration: transitions are 150ms ease-out (dialogs 200ms) and describe a state change. Only Proxy moves on his own.
