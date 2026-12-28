---
status: accepted
---

# Tailwind CSS v4 and shadcn/ui instead of Mantine, with design tokens shared with mobile as plain CSS

**Context**: The web app starts from the fullstack template (`c:/dev/fullstack`), whose web and admin
apps use Mantine. Shelf also has a native mobile app (Expo, styled with Uniwind, a Tailwind for React
Native). Web and mobile should look like one product: the same colours, radius and type scale. They
should also share them from one place, so that a design pass changes one file, not two code bases.

**Decision**: The web app uses Tailwind CSS v4 and shadcn/ui on its default Radix primitives. The
components are copied into `apps/web/src/components/ui/` and edited in place. The design tokens live
once, in `@shelf/shared`, as one CSS file. It defines shadcn's semantic token set (`background`,
`foreground`, `primary`, `muted`, `destructive`, `border`, `ring`, `radius`, and so on, each with its
`-foreground` pair where shadcn has one) as plain CSS variables in `:root` and `.dark`. That file holds
plain CSS variables only (an `@theme` block at most). It has no `@apply` and no other Tailwind-only
rules, so Uniwind imports it unchanged. The `@theme inline` mapping that turns the variables into
Tailwind colours belongs to each app, never to the shared file. Dark mode follows the system setting.

**Why**: Mantine has no React Native counterpart. Keeping it would mean two styling systems and two
token sources that drift. Tailwind runs on both platforms (Tailwind v4 on the web, Uniwind on mobile),
and shadcn's token names are also used by react-native-reusables, its React Native port. One CSS
file of variables is the smallest thing both build tools can read as is. Owning the shadcn components
means a design pass changes tokens, then components where needed, with no library upgrade in the way.

**Amendment**: the variables are written as `@layer theme { :root { … } :root:where(.dark) { … } }`,
not as bare `:root` and `.dark` rules. Uniwind only reads a theme written that way, and takes a bare
`.dark` for a utility class, leaving the phone light. See the comment in
`packages/shared/src/tokens.css`.

## Considered Options

- **Keep Mantine on the web, tokens duplicated for mobile.** Rejected: two token sources drift, and
  Mantine's theme object can't be read by Uniwind.
- **Tokens as a TS object, turned into CSS by each app.** Rejected: it adds a build step on both sides
  for no gain, when both tools already read CSS variables.
- **A component library shared between web and mobile.** Rejected: DOM and React Native components
  don't share code well. Sharing tokens and copy gives most of the consistency for little of the cost.

## Consequences

- The token values start as placeholders; the design pass changes `@shelf/shared`'s CSS, not screens.
- Anything that goes in the shared CSS must stay Uniwind-compatible: plain variables, no `@apply`.
- shadcn components are our code: upgrades are manual and deliberate (`shadcn add` then review).
- The repo departs from the template here; template web conventions that assume Mantine don't apply.
