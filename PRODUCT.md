# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Users

About 10–50 people, each invited by an Admin, who meet in Book clubs: there can be several, and a person is in none, one or more. Members catalogue the books they own and want. They also look at each other's shelves to see what the rest of their Circle (everyone in a Book club with them) has and is reading. At most two Admins run the site (`GLOSSARY.md`, Admin). Blog readers are the only audience outside the group; they don't sign in.

## Product Purpose

Hexbound gives each member one Library of their real books. A Library holds owned books and a Wishlist, Readings (including re-reads and abandoned attempts), ratings, notes and Tags. Members add a book by scanning or typing its ISBN, or bring an Audible library in from its data export, so they rarely type metadata by hand. A Library is seen (all but its reading times) by its owner's Circle, so people can see what those they read with hold and are reading. Success is Book clubs whose members' shelves are complete and kept up to date with little effort, and who can browse each other's Libraries.

## Positioning

Hexbound is a closed, invite-only space for a few Book clubs, not a public social network. There are no ads, no public profiles, no feed and no recommendation algorithm. It records the specific Editions people own: a collector's and a standard Edition of the same work are different Editions, and Format (physical, ebook, audio) is tracked. Everything in a Library is visible to its owner's Circle, but its reading times, which are its owner's alone. Nobody outside can sign in or browse it, though what a Library command answers in Discord can be read by the channel.

## Operating Context

- Mobile: a native app for Android; there is no iOS app. Members use it with books in hand, at home or in a shop, to scan ISBNs (sometimes a queue of them), add books, log Readings and browse.
- Web: a full client with every member feature, plus Admin mode (`GLOSSARY.md`) and the public blog.
- Sign-in is Google only, after an Admin has sent an Invitation. There are no passwords.
- Discord: one Hexbound bot lives in the group's Guilds. It has fun features (slash commands, Reactions, Timed posts) switched on per Guild, Meeting posts for the book club, and Library commands for a User with a Discord link.

## Capabilities and Constraints

- Vocabulary in code and docs follows `GLOSSARY.md`. UI copy follows "Words on screen" below.
- ISBN lookup takes up to about 8 s and answers `found`, `candidate` (to confirm), `not_found` or `unavailable`. The UI must handle all four. A book that can't be found can be added as a manual Edition, and "try again" bypasses the 7-day miss cache. Looking up a book never adds it: adding to the Library is a separate, explicit step.
- Spoiler Tags and spoiler Quotes are blurred for viewers.
- A Library command answers in the channel, so people there who are not Users can read what it shows about Libraries. This is chosen knowingly. Notes and Quote comments are never posted.
- Covers are third-party URLs and are often missing, so a placeholder cover is a normal case, not an edge case. Hexbound hosts no images, except the images Admins upload for Blog Posts (ADR 0005).
- The backend is a Rust API with a generated TS client, `@shelf/contract`. It runs on free tiers ($0/month), so cold starts and slow first responses happen.

## Evidence on Hand

There are no real testimonials, user counts, press or blog content yet. Do not invent any. The domain is described by `GLOSSARY.md` and `docs/adr/`.

## Product Principles

1. A Library is its member's, and open to their Circle, which sees everything in it.
2. Adding a book should be as easy as scanning it. Cataloguing must never feel like data entry.
3. Record what is actually on the shelf: exact Edition, Format, ownership and every Reading, including abandoned ones.
4. The product exists for reading together, and reading should feel rewarding. Stats, goals and light gamification are welcome when they work for the member: they celebrate reading, they don't pressure it.
5. Be calm and trustworthy: no dark patterns, no engagement bait, no lock-in, and honest states when a lookup or the server is slow.

## UX Principles

They apply to both apps, to push notifications and to the Discord bot, which speaks in the same voice: its replies, command descriptions and Meeting posts follow principles 1 and 2 and "Words on screen". Only the texts Admins write for it (Songs, Triggers, Birthdays, replies) keep their own tone. `docs/pages/shared.md` cites the principles by number.

1. **Everyday words.** Copy says "book", not Library Item. `GLOSSARY.md` rules code and docs; "Words on screen" rules copy. French is casual, the way you would say it aloud to a friend (« Ça n’a pas marché », not « L’opération a échoué »), without slang. It says "tu", never "vous", and addresses someone only where that helps, sign-in's description included; sign-in's error messages, the privacy page and the public blog address nobody directly (the English privacy page says "you").
2. **Warm in few places.** First visit, empty states, a finished book and a Badge get one warm line each. Everything else is plain: no jokes, mascot voice or exclamation marks. Proxy, the mascot, is a comfy visual on the web: silent and delicately interactive, but not the voice.
3. **Celebrate quietly.** Only a finished book, a Badge or a reached Reading goal, and only if it happened today or yesterday. One line in place, shown once, nothing to dismiss. Abandoning a book is neutral.
4. **Empty invites, missing is normal.** Your own empty section says what goes there and offers one action. On someone else's Library, empty sections are hidden. Missing covers and metadata are never flagged; ask only when the answer helps right then, such as the page count when a Reading starts.
5. **A number earns its place.** It feels good, shows a habit, gives an insight or helps you remember. The landing page shows at most two: Reading goal progress if a goal is set, and the Streak if it is alive. It never suggests setting a goal, and a broken Streak goes unmentioned.
6. **Your Circle as it is now, not as events.** What people are reading, who owns this book, the next Meeting and who is going. No activity feed and no endless scroll. "Reading now" is grouped by person, most recently active first, without dates.
7. **Nothing is private inside your Circle.** Notes and Quote comments included. There is no setting. Joining a Book club is the one moment the app asks, and it says what joining opens.
8. **Frequent actions stay short (web).**
   - Add a book: once the ISBN is in, one press adds it as owned. Wishlist and borrowed sit at the same step, nothing else is required, and the field is ready for the next book. Exception: scanning with the phone camera takes two presses for one book, Done and then the scan list’s add, since scanning alone never adds.
   - Log progress: type the number on the landing page and confirm.
   - Start or finish a Reading: one press. Rating is offered after finishing. Exception: where the
     timer takes its place (a book being read in your Library, and on the landing page or the book’s
     page while its timer runs), Finish is in the book’s menu. Reaching the last page offers it beside the book again.
   - Progress, starts and finishes are dated today by default.

Later, not now: comparing people, unread counts and gamified Streaks, if designed to encourage and never to shame.

### Words on screen

The product is called "Hexbound", in both languages. "Shelf" is its technical name and is never shown.

Every other term keeps its glossary word, in lowercase mid-sentence.

| Glossary              | English                                        | French                                    |
| --------------------- | ---------------------------------------------- | ----------------------------------------- |
| Edition, Library Item | book ("edition" only when two versions differ) | livre (« édition » only then)             |
| User                  | the person's name, "member"                    | le nom de la personne, « membre »         |
| Circle                | your circle                                    | ton cercle                                |
| Book club             | book club                                      | club de lecture                           |
| Organiser             | organiser                                      | organisateur                              |
| Reading               | started, finished, read twice                  | commencé, terminé, lu deux fois           |
| Sitting               | reading time; the timer                        | temps de lecture ; le chrono              |
| Abandoned             | abandoned                                      | abandonné                                 |
| Loan                  | lent to Marc, borrowed from Marc               | prêté à Marc, emprunté à Marc             |
| Streak                | 7 days in a row                                | 7 jours d’affilée (« série » is a Series) |
| manual Edition        | a book you added by hand                       | un livre ajouté à la main                 |

## Accessibility & Inclusion

- WCAG 2.2 AA on web and mobile.
- Bilingual French and English from day one. All copy is translatable, and layouts must tolerate French text running about 20–30% longer.
