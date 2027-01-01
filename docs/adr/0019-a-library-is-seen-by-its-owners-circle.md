---
status: accepted
---

# A Library is seen by its owner's Circle

**Context**: Hexbound was a space for one reading group, and every User read every Library (ADR
0014). It is now to hold several Book clubs for different sets of people.

**Decision**: What is in a Library is read by its owner and their Circle: the Users in at least one
Book club with them. It replaces ADR 0014's "every signed-in User". Inside the Circle nothing else
changes: notes and Quote comments are included, there is no setting, and Sittings stay the owner's
(ADR 0017). Admins are gated like anyone else, though they manage every Book club. Only a club's
Organisers send its invitations, and an Organiser is appointed from the people already in it, so an
Admin cannot get into a club, or a Circle, on their own. Joining a Book
club takes the User's consent, since it opens their Library to the people in it. The shared
catalogue (Editions, Authors, Series, Tags) is not gated.

**Why**: People who do not share a Book club have no reason to read each other's Libraries.

## Considered Options

- **Keep everything visible and scope only Meetings to Book clubs.** Rejected: limiting who sees a
  User's data is half the purpose.
- **A visibility setting per User.** Rejected, as in ADR 0014: a choice nobody is expected to make.

## Consequences

- Every read of someone else's data has to pass the gate, in the API, the apps and the bot: the cost
  ADR 0014 avoided.
- A User in no Book club sees only their own Library.
- A Loan stays its record: the other User's name is shown to whoever sees the Library, even outside
  that User's Circle.
- A Library command answers for the caller's Circle, in a channel that others can read.
- The privacy policy and `PRODUCT.md` must say so.
