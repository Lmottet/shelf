---
status: accepted
---

# Others see where a User is, not how they got there

**Context**: ADR 0014 lets every User read every Library. On another's copy that listed each Reading
with its dates, and every Progress entry with its day.

**Decision**: The list of a Library Item's Readings and a Reading's Progress entries are read by their
owner only, in the API as in the apps. Admins are no exception. On another's copy a User sees the
Reading status and, while it is being read, the current position.

**Why**: Where someone stands in a book is worth sharing. The trail of how they got there is not
something the others need.

## Consequences

- Finished books and their finish dates still show in a member's statistics.
- The current position still carries the day it was logged, which orders a member's books being read.
  No screen shows it on their copy.
