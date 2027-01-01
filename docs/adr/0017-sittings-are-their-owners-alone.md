---
status: accepted
---

# Sittings are their owner's alone

**Context**: ADR 0014 lets every User read every Library. That included ended Sittings, which say on
what day and at what hour someone read.

**Decision**: A Sitting is read by its owner only, in the API as in the apps. Admins are no
exception. This is one exception to what the Circle sees (ADR 0019, which replaced ADR 0014).

**Why**: Nobody else should see the precise date and hour at which someone read. That is the whole
concern, so what says less stays visible.

## Consequences

- Sittings still count towards the Streak, Badges and active years, which others see: these say at
  most that a User read on a given day.
- The Progress entry logged when a timer stops is its owner's like any other (ADR 0018). Others see
  its position, and the API gives the day of it, not the hour.
