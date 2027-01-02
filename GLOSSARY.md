# Hexbound

A closed space where invited people catalogue the books they own and want and see the Libraries of their Circle, with book clubs, a Discord bot and a public blog written by the Admins.

## The product

**Hexbound**:
The product's name wherever a person reads it.
_Avoid_: Shelf in anything a person reads (it is the technical name only)

**Shelf**:
The technical name of the same product: its repository, code and technical resources, including ones created later.
_Avoid_: Hexbound for a technical resource

## People

**User**:
A person who has signed in with Google after being invited. Every User has exactly one Library. Has a language (French or English) used for the apps and everything Hexbound sends them.
_Avoid_: Account, customer

**Member**:
The everyday word for a User, Admins included, in copy and page docs. It does not mean being in a Book club. In code, `member` is the role of a User who is not an Admin.

**Admin**:
A User with the admin role; there are at most two, with equal powers. Writes the Blog Posts, invites people into Hexbound, manages Tags, is always an Organiser, and can rename or delete any Book club and say who is in it and who organises it, though not see its Meetings unless in it. Cannot be removed through the app.
_Avoid_: Owner, superuser

**Disabled**:
Said of a User an Admin has locked out of Hexbound, on the web, the mobile app and the Discord bot, until an Admin enables them again. Nothing of theirs is removed. An Admin cannot be Disabled.
_Avoid_: Banned, suspended, deactivated, removed (that deletes the User)

**Admin mode**:
The part of the web app where an Admin does Admin work, with its own navigation. Outside it, an Admin sees what any User sees.
_Avoid_: Admin session, Admin view, back office

**Session**:
A login of a User on one device or browser, which can be revoked. Ends after a period of inactivity or a maximum lifetime.
_Avoid_: Token, cookie

**Login attempt**:
A Google sign-in that has started but not finished. Lives for minutes and can be used once.
_Avoid_: Pre-login session

**Invitation**:
An email address an Admin has allowed to join Hexbound.
_Avoid_: Invite code, signup

## Library

**Library**:
The one collection of Library Items that belongs to a User. Every User in its owner's Circle can see it, with everything in it but its Sittings and the history of its Readings and Progress entries.
_Avoid_: Collection, shelf, bookcase

**Edition**:
A specific published version of a book, identified by its ISBN when it has one, holding the descriptive metadata (title, authors, cover URL, publication year, language, Format, Length). Shared by all Users. A manual Edition is one a User typed in, for a book no provider knows. It behaves like any other, except that its ISBN is optional, and that it is the only kind whose ISBN an Admin can change. An audio Edition taken from a User's Audible data also keeps Audible's identifier of the recording (ASIN). One that the import created is not typed in, and says it came from Audible; it behaves like a manual Edition, ISBN included.
_Avoid_: Book (too vague), title, ISBN record

**Author**:
A person who wrote Editions, shared by all Users. An Edition lists its Authors in order; translators are not Authors, and illustrators are only when the Edition has no writer.
_Avoid_: Writer, contributor, creator

**Series**:
A named, ordered set of Editions that belong together, shared by all Users and curated by them. An Edition can belong to several Series. A shared world spanning other Series, or one reading order of them (publication, chronological), is a Series too.
_Avoid_: Saga, cycle, collection, universe, reading order

**Series position**:
Where an Edition sits in a Series: an optional decimal number that sets the order (0.5, 1, 4.1), plus an optional label as printed ("T4 – partie 1"). Editions of the same book, such as a collector's and a standard, can share a position. Editions at the same position in a Series are the same tome, whatever their language.
_Avoid_: Volume, tome, number

**Library Item**:
One Edition placed in one Library, carrying the owner's personal data: among it a rating (the owner's mark for the book) and notes (their free text about it). It is owned, borrowed or on the Wishlist. A Library holds at most one Library Item per Edition. A collector's and a standard Edition of the same work are different Editions, so both can be present.
_Avoid_: Entry, copy, book

**Wishlist**:
The Library Items a User wants but does not own yet.
_Avoid_: Wanted list, to-buy

**Borrowed**:
Said of a Library Item the User has or had in hand without owning it, from another person or a public library. It stays in the Library after it goes back.

**Loan**:
A book passing from one person to another for a while: lent from an owned Library Item, or received as a borrowed one. The other person is another User, who must be in the Circle of whoever records it, or just a name. It stays between two Users who stop sharing a Book club. Between two Users, either records it, naming the other, and it shows on both sides at once. It ends when the book is returned; a Library Item keeps its past Loans and is in at most one open one, whether its owner recorded it or another User lent it and the item is linked as borrowed. Visible with the Library, the other person's name included.
_Avoid_: Lending, borrowing (as nouns)

**Format**:
How an Edition is consumed: physical, ebook or audio.

**Reading**:
One pass through a Library Item, with a start date and a finish date, either of which may be unknown. It is open until it ends as finished or abandoned (DNF), on the finish date or on an unknown one. For an abandoned Reading the finish date records when the User abandoned it. A Library Item can have many Readings, since a book can be read more than once. The list of an item's Readings is its owner's alone; others see its Reading status and the books finished, with their finish dates.
_Avoid_: Read, session; stopped (a Reading is abandoned, a timer is stopped)

**Length**:
How long an Edition is, in the unit its Format uses: a page count for physical, a chapter count for ebook, a duration for audio. Shared by all Users; may be unknown.
_Avoid_: Size, page total

**Progress entry**:
Where a User stood in a Reading on a given day: the page reached (physical), the chapter being read (ebook) or the time remaining (audio). A Reading keeps all its Progress entries; the latest is its current position. Logging progress never starts or finishes a Reading. The entries are their owner's alone; others see the current position of a Reading in progress.
_Avoid_: Bookmark, checkpoint, update

**Sitting**:
One stretch of reading or listening within a Reading, from a start time to an end time, less its Pauses. It counts on the day it started, even past midnight. Visible to its owner only.
_Avoid_: Session (that is a login), reading session, timer

**Pause**:
A break within a Sitting, from when the User pauses it to when they resume it. It is not reading time.
_Avoid_: Break, interruption

**Quote**:
A passage a User copies from a book into one of their Library Items, with an optional location (a page or a chapter), an optional comment and a spoiler flag. Visible with the Library, comment included.
_Avoid_: Citation, excerpt, highlight

**Reading status**:
Where a Library Item stands now, derived from its current Reading (not started, reading, finished, abandoned). The current Reading is an open one if there is one, else the ended one with the newest date, one with no dates coming last.

**Reading goal**:
A target a User sets for one calendar year, in books finished or in pages read. Optional, and set again each year.
_Avoid_: Challenge, target

**Streak**:
The run of consecutive days on which a User logged progress, started or finished a Reading, or started a Sitting since ended. Still alive until the end of the day after the last such day.
_Avoid_: Chain, combo

**Badge**:
A mark a User earns once when their reading meets a fixed condition, such as a number of books finished or a Reading goal reached. Visible with the Library.
_Avoid_: Achievement, trophy, success

**Tag**:
A label defined by an Admin and applied by Users to their Library Items. Carries metadata such as whether it is a spoiler.
_Avoid_: Category, label, genre

**Mood**:
A Tag that says how a book feels to read, such as cosy, dark or fast-paced. Applied like any Tag, and shown apart from the others.
_Avoid_: Vibe, atmosphere, feeling

**Tag Suggestion**:
A User's request to add a Tag to the Admins' list, reviewed by an Admin on a dedicated page.
_Avoid_: Tag request

## Book club

**Book club**:
A named set of Users who meet around books. There can be many, and a User is in none, one or several. A User joins one only by accepting a Club invitation, and can leave it.
_Avoid_: Group, club on its own in code and docs

**Organiser**:
A User whom an Admin has allowed to create Book clubs; every Admin is one. An Organiser runs only the Book clubs they organise (their name, who is in them, their Meetings) and is in each of them. Creating a Book club makes its creator its first Organiser, and a Book club can have several.
_Avoid_: Owner, moderator, host

**Club invitation**:
An Organiser's request that an existing User join their Book club, which that User accepts or not. It never lets anyone into Hexbound: that is an Invitation.
_Avoid_: Invitation on its own, join request

**Circle**:
The other Users who are in at least one Book club with a User. It is mutual, and does not pass on: two Users who each share a Book club with a third, but none with each other, are not in each other's Circle. What is in a User's Library is seen by them and their Circle only.
_Avoid_: Group, friends, network

**Meeting**:
A gathering of one Book club, organised by one of its Organisers, open to every User in that Book club, at a set time and optionally a place, an online link and the books it discusses. Can be cancelled, which keeps it in the club's history.
_Avoid_: Event, session, club

**Answer**:
A User's reply to a Meeting: going or not going. A User with no Answer has not replied. An Organiser of the Book club can set or change anyone's Answer.
_Avoid_: RSVP, attendance, registration

**Answer request**:
A notification asking a User of the Meeting's Book club who has not answered it yet whether they are going. Sent a few times as the Meeting approaches.
_Avoid_: Nudge, RSVP reminder

**Reminder**:
A notification the evening before a Meeting, sent to the Users going.
_Avoid_: Alert

## Blog

**Blog Post**:
A public article written by one Admin, its author, in one language, with a draft or published state. May carry its own rating, which has nothing to do with any Library, and a Poster.
_Avoid_: Article, entry

**Reference**:
A Blog Post's link to an Edition, a Series or an Author, or a Meeting's link to an Edition or a Series, shown with the catalogue's metadata and never with anyone else's Library data. A Blog Post or a Meeting lists its References in order.
_Avoid_: Referenced Edition, link, mention

**Poster**:
The headline image of a Blog Post, uploaded by an Admin.
_Avoid_: Cover (that belongs to an Edition), banner

## Discord

**Guild**:
A Discord server that the Hexbound bot is in, or has been in. Its settings are its own: which fun features are on, which Book club's Meetings it posts, if any, and its post channel, where the bot writes what it posts on its own.
_Avoid_: Server, Discord server

**Reaction**:
Anything the bot does on its own after a message, as opposed to answering a slash command.
_Avoid_: Auto-reply, auto-response

**Silence**:
Eight hours, started with `/shh` by anyone in a Guild, during which the bot makes no Reaction and posts no random Song there. Birthdays are still posted and slash commands still answer. An Admin can end it early.
_Avoid_: Mute, snooze, pause

**Song**:
A named text that the bot can post on request or at a random time.
_Avoid_: Lyrics, tune

**Trigger**:
Keywords and the reply the bot posts when a message contains one of them.
_Avoid_: Auto-response, keyword rule

**Random reply**:
A reply the bot now and then posts after a message, whatever the message says.
_Avoid_: Random response, random message

**Command reply**:
A line the bot can answer with when a given fun slash command is used.
_Avoid_: Canned response

**Birthday**:
A day and month with a text the bot posts that day in the Guilds it is limited to. Written by an Admin and tied to no User or Discord identity.
_Avoid_: Anniversary, birthday wish

**Timed post**:
A Birthday or a random Song that the bot posts on its own, at a set time, in a Guild's post channel. Unlike a Reaction, it answers no message.
_Avoid_: Scheduled message, announcement

**Meeting post**:
A message the bot posts in a Guild's post channel about a Meeting: when it is announced, changed or cancelled, and the evening before it. Only in the Guilds that post that Meeting's Book club. Names no one, pings no one, and does not replace the notifications Users get in the app.
_Avoid_: Meeting announcement, event post

**Discord link**:
The pairing of one Discord identity with one User, so the bot knows whose Library a Library command is about. One-to-one in both directions. Made by the User on the web, ended by the User, and gone when the User is removed or an Admin changes their email.
_Avoid_: Connection, Discord account (the thing linked is an identity, not an account), integration

**Link request**:
A `/link` that has been asked for and not yet confirmed. Carries a one-time web address that lives ten minutes and works once; a newer one from the same Discord person replaces it.
_Avoid_: Link token, pairing code

**Library command**:
A slash command that answers a question about Libraries (who owns a book, what a member is reading, what is on their Wishlist), for a User with a Discord link, about that User's Circle. Answers in the channel.
_Avoid_: Query, lookup

## Mascot

**Proxy**:
The mascot: a black cat drawn in the web app. A comfy visual, silent and delicately interactive, but not the voice of Hexbound: Proxy never says or explains anything.
_Avoid_: the cat, pet, avatar; bare "proxy" for a network proxy
