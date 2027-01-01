---
status: superseded by ADR-0018
---

# Nothing is private among members

**Context**: Shelf is a closed, invite-only space for one reading group. Each Library could be private
or visible, and notes and Quote comments were read by their owner only.

**Decision**: Every signed-in User reads every Library, notes and Quote comments included. There is no
setting. Nothing becomes readable without signing in: the public blog is unchanged. Writes stay with
the owner.
Two things are narrower: Sittings (ADR 0017), and a Library's Reading and progress history (ADR 0018).

**Why**: The group exists to see what the others hold and think of it. A private default hid Libraries
nobody had meant to hide, and the gate had to be repeated in every feature that shows one.

## Considered Options

- **Visibility setting, visible by default.** Rejected: it keeps the gate, and its cases in every
  feature, for a choice nobody is expected to make.
- **Everything visible but notes and Quote comments.** Rejected: they are what members would want to
  read from each other.

## Consequences

- The privacy policy must say so.
- A manual Edition is shared like any other: everyone finds and adds it, an Admin corrects it, and it
  stays when the User who typed it in is removed. It holds its ISBN against a provider's answer.
- The Discord bot still never posts notes or Quote comments: a channel can hold people who are not
  Users.
