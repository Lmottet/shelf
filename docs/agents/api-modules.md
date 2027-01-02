# API modules

The dependencies between the modules of `apps/api/src`, and the rules that cross them. What one module does and keeps to itself is in the `//!` comment at the top of its file: read that too. Keep a new fact there unless it spans modules.

## Flat shared modules

`config`, `email`, `ids`, `isbn`, `error`, `state`, `router`, `middleware`, `access` (route policies), `extract` (`Json`/`Path`/`Query` that answer `ApiError`), `ratelimit`, `limits` (those the apps copy), `clock` (now, today in Europe/Paris, and a Paris date and hour as an instant), `day` (a calendar date and its `YYYY-MM-DD` wire shape), `language` (`fr | en`: a Post's and a User's), `text` (what strings must fit, and `fold`, which drops case and accents), `remote` (calling another service: the client, a size-capped read and a failure safe to log, for Google sign-in, the ISBN providers, Expo and storage), `db`, `openapi`, `shutdown`, `memory` (logs the process's resident memory), `report`, `timer`, `typeahead`, `storage` and `auth/` (Google sign-in, Sessions, extractors).

## One module per entity or feature

`authors`, `blog`, `series`, `libraries`, `editions`, `items`, `loans`, `progress`, `reading_access`, `sittings`, `readings`, `tags`, `quotes`, `meetings`, `lookup`, `invitations`, `users`, `lockout`, `push`, `stats`, `holders`, `reading_now`: each holds its handlers, SQL and types. Shared pieces sit in the lowest module that needs them, so dependencies point one way. Text enums derive `sqlx::Type`; select them as `col AS "col: Enum"` and bind them as `value as Enum`. Keep `main` thin; no repository traits or service layer without a real need.

## Users

`lockout` holds what an Admin does to a User's way in (disable, enable, change email). It sits above `auth::sessions` and `discord::links`, which end the Sessions and remove the link in its transaction; no module uses it. It locks the User's row, as sign-in does (`users::recognise`).

## Libraries and Editions

- A Library is read by its owner and their Circle (ADR 0019), but its Sittings (ADR 0017) and its Reading and progress history (ADR 0018). `libraries::read` is the gate: a route under `/libraries/{id}` asks `libraries::read_one` before anything else, and a read across Users puts `in_circle(viewer, owner)` in its WHERE clause. A write, or a query on someone's own data, names the owner there (no row: 404).
- `clubs` owns Book clubs, their people and Club invitations. `meetings` asks it how a User stands to a club (`clubs::standing`); it calls nothing of `meetings`' but the rows a departure or a deletion takes with it.
- Every User sees every Edition and searches them all (`GET /editions`, by the rule `/owns` uses). `editions::manual` only types one in (`source = 'manual'`), after which it is corrected like any other.
- `editions::edition_query!` is the only column list of an Edition, and `editions::by_ids` the only place an `Edition` is built: other reads and writes find the id and load through it, and `editions::listed` is what sorts and caps a list of them.
- `authors::links` owns an Edition's ordered Authors (matching, link writes) and never imports `editions`, which builds on it; `series::memberships` does the same for Series memberships.

## Items, Readings, progress

- `items` owns `ReadingStatus`, a Reading's `Outcome` and everything that answers with items (a viewed Library, a Tag applied to one). It asks `libraries` for a viewed Library's header, `tags` for an item's Tags and `progress` for current positions.
- `readings` uses `items`, `progress` and `editions` (to fill the Length given when a Reading starts). Neither `libraries` nor `tags` uses `items`.
- `quotes` uses `items` (the own-item and item-in-Library checks, the notes cap its comment shares), `libraries` (the viewed Library exists) and `editions` (the books in an owner's list of Quotes). No module uses `quotes`.
- `reading_access` answers whose a Reading is (the owner's, locked or not) for what hangs off one. It sits below `progress` and `sittings`. `readings` edits and removes the Reading itself in its own SQL.
- `reading_days` says which days a Reading allows, for its own dates (`readings`) and for what is logged on it (`progress`). Pure; `reading_access` hands it out with a Reading.
- `progress` owns Progress entries (and `finish_entries`, which marks those a finish added by itself), their unit, bounds and percentage, the batch read of current positions, and the last day each item's open Readings were started or logged on. It depends only on `editions` (Format and Length) and never calls `items` or `readings`, so that both may call it. It names the owner in its own SQL, except the two batch reads (current positions, last days), where the caller decides whose.
- `sittings` owns the `sittings`, `sitting_pauses` and `sitting_entries` tables, their writes, and the running timer. It calls `progress` to log where a stopped timer left the reader, and `readings` calls it to stop the timer of a Reading that ends; it names the owner in its own SQL. `readings::history` reads the start of ended Sittings in its own SQL. An ended Sitting's reading time (its `read_minutes`: the Pauses are not reading time) is worked out here only.
- `stats` computes stats, the Streak and Badges on demand. What was read comes from `readings::history` (which takes `Outcome` from `items` and calls nothing there), the rest from the other modules' tables in its own SQL and from `tags::by_ids`, the own and viewed routes sharing one implementation (`Subject`, `libraries::read_one` finding the owner). Daily page gains are worked out by one pure function for both stats and Badges, and `stats::finished` lists the finished Readings, with Edition cards from `editions::by_ids`.

## Composed reads

Each only composes other modules' reads.

- `holders` ("who owns this?", for one Edition or a typed search): only `discord` uses it (`holders::owned`, the one read behind the owned search and `/owns`). It uses `editions` (`require`, `search`, `listed`), `items` (`holdings`, which selects `lent`), `libraries` and `series` (`memberships::sharing_a_place`, the Editions of the same tome, from `edition_series` alone). It writes no `lent` SQL of its own.
- `reading_now` (what the other Users are reading now): no module uses it. It uses `items::being_read` (the items whose Reading status is `reading`, whose they are and in what order ties fall), `progress` (current positions, and the last day, which orders people and books and never leaves the API) and `editions::by_ids`.

## Loans

`loans` owns the `loans` table and every Loan handler; what a change makes of a Loan is decided in `loans::change`, which takes the facts read under lock and asks no database. It uses `items` (`Ownership`, the owner's item check and row lock, the item-in-Library check, `borrow` for "add as borrowed", the owner's item shape), `editions` and `users` (`UserName`). No module but `items` uses it, and only `loans::open`.

- One Library Item is in one open Loan at most, its own or one linked to it: `loans::open` is the one place that asks, for `items` (which refuses an ownership change meanwhile) and for every Loan write, with the item locked. It never calls `items`.
- `items` reads the `loans` table itself only for `lent`.
- The one read that answers with Loans and names neither side is a viewed item's (`list_library_item_loans`): the item's own Loans and another User's linked to it.

## Lock order

The order every transaction follows is in `AGENTS.md`, "Lock order". The detail behind it:

- A step may be skipped, never taken after a later one: nothing locks a target or a Post while holding a Meeting.
- A Sitting write, and a Reading edit since it may stop one, locks the writer's `users` row (`FOR NO KEY UPDATE`), then the Reading's: one User's Sittings are written in turn, so that the overlap check holds.
- A write of a Reading locks its Library Item (`reading_access::hold_item`) before any Reading: after the User's row where it takes that one, and before Sittings. Removing an item takes the same order, through its cascade.
- A Library Item's row is locked before its Loans' rows (the direction a removal cascades): whatever starts or reopens a Loan, or changes an item's ownership, takes `items::lock_own_item` first (`items::borrow` is the exception: its upsert locks the row).
- Loan writes lock the User a Loan names (both Users, in id order, when a borrower records it), then item rows in id order, then Loans. Where the Loan says which item or Edition, it is read unlocked first and checked again once locked. A reopen also looks at the linked item with the Loan held, for a link made since it read: that lock never waits (`SKIP LOCKED`).
- Removing a User keeps that order: it locks them, then (the `users_keep_borrower_name` trigger) their items and the Loans on those items or naming them, each set in id order, before anything is changed.
- Discord content: a write holds its entry's row, then (`FOR KEY SHARE`, in id order) the Guilds it is or will be linked to, then its link rows (`content::scope::replace_links`); deleting a Guild takes the Guild, then its links.
- One exception is accepted: removing a User locks the User, then, through `ON DELETE SET NULL`, the Meetings they announced; only a former Admin, demoted by hand, has any.

## Catalogue merges and deletions

The Author and Series merges call `blog::references::repoint` in their transaction, and their deletions `blog::references::lock_posts` before the cascade: the only `authors` → `blog` and `series` → `blog` edges. The Author ones are in the `authors` handlers, since `links` sits below `editions` and so below `blog`. The Series merge also calls `meetings::references::repoint` and the Series deletion `meetings::references::lock_meetings`, each after the `blog` call: the only `series` → `meetings` edge.

## Blog, Meetings, push, timer

- `references::hold_targets` is how both `blog::references` and `meetings::references` hold what they point at: the one place that lock order's catalogue step is written for References.
- `blog` builds its Edition cards with `editions::by_ids` and reads Series and Author names with its own SQL, never calling `series` or `authors`. `blog::images` is the only caller of `storage`.
- `meetings::write` holds the Admin writes and the notification columns (`schedule_set_at`, `changed_at` and its flags). `meetings::answers` owns the Answers and builds what says who is coming (the counts, `my_answer`, the lists), writing under the same Meeting row lock.
- `meetings::notifications` owns which pushes are due, to whom, their claims and their fr/en wording, and calls `push`. `meetings::posts` owns the Discord Meeting posts (French wording) and sends them through `discord::posts`; it asks `meetings::answers` how many are going, and shares with `meetings::notifications` the rules of `meetings::schedule` (the quiet time after an edit, the evening before) and the start in words of `meetings::dates`.
- `meetings::references` builds its Edition cards with `editions::by_ids` and reads Series names, and the title or name a push gives, with its own SQL. A Meeting write holds the Reference targets before it locks the Meeting.
- `push` reads `auth::sessions` for the expiry rule that picks recipients. It keeps the tickets awaiting their receipts in memory, takes Users, a text per language, a channel and a payload, and names no feature module.
- Dependencies go `timer` → `meetings` → `push` and `discord`, `timer` → `discord::timed_posts`, and `timer` → `push` for the receipts: a write wakes the timer through `AppState::timer_wake`, never through `timer`. `timer` calls a fixed list of jobs, each answering when it is next due and catching its own panic, and starts again after a delay if its loop panics.

## Discord

- The bot runs inside the API (ADR 0006). Every gateway event goes through `discord::Intake`, which the connection feeds without ever waiting (Guild writes are queued, in order, and retried) and which tests call through `discord::handle_event`, one Intake for one event's JSON. `AppState::discord` is what handlers may ask it.
- `discord::timed_posts` is a job of `timer`: it works out what is due from the content and Guild settings caches (both wake the timer when they change) and writes to Postgres only to claim what it posts: a Birthday as a row of `timed_posts`, a random Song by swapping `guilds.next_song_at`.
- `discord::posts` is the one place a message or a reaction is written to a channel: `to_post_channel` for the Guild's channel for timed posts, `to_channel` and `react` to answer where a message was. A send Discord may or may not have had is tried again at once with the same nonce; a claim is given back only when nothing can have been posted, except Meeting posts, which also take that risk again later.
- `discord::reactions`: each Reaction is one file, pure, giving an `Action`; `IN_ORDER` lets the first one win, `may_react` is the one gate (the Guild's switch and `/shh`, as held, and asked of the database again once a Reaction has something to do) and `carry_out` the one place that acts.
- A write to `guilds` ends in `discord::settings::saved` (the held settings are dropped and the timer woken); only the timer's own claims just drop them, since it must not wake itself.
- `discord::silence` is `/shh` and `DELETE /discord/guilds/{id}/silence`; it stops Reactions and random Songs, never Birthdays or commands.
- `discord::content` holds Songs, Birthdays, Triggers, Random replies and Command replies: one module per kind, `content::scope` for the Guild scope every kind shares (`all_guilds` or its own `<kind>_guilds` links, never widened by a deleted Guild; Birthdays have no `all_guilds`), and one in-memory `content::cache` the bot reads (`content::content`), reloaded every 5 minutes and after each committed change: an Admin writes an entry through a `content::ContentWrite`, whose commit reloads it (a Guild's deletion calls `content::changed` itself). It and the Guild settings cache are both a `discord::reload::Reloading`.
- `/sing` suggests Song names from that cache, within Discord's deadline, so it orders them as `typeahead` does (names starting with what is typed first) without using it (`typeahead` asks the database), with `content::fold` ignoring only case and accents.
- `discord::links` owns the `discord_links` and `discord_link_requests` tables: `/link`, the endpoints that preview, confirm and cancel a Link request (its token only in the body), and whose User a Discord identity is, which dispatch reads before acknowledging a command for a linked User or an Admin, under the one deadline shared by everything read before answering. The web page keeps the token from the address's fragment in the tab, out of every URL.
- `discord::library_commands` answers `/owns`, `/reading` and `/wishlist`. `/owns` reads `holders::owned` (ISBN, or every word in title or Authors, matched by `typeahead::keys`), lists them with `editions::listed` and only shapes the answer. The other two read one member's Library through `libraries::of_owner`, with the caller's User as viewer, and the Editions they list through `items::editions_on`, and write no SQL of their own against them. Who can be named, and whom a typed name means, are `users::names` and `users::named`.
- `discord::reply` is the language and the 10-line, 2,000-character shape such an answer has; `ForLinked::limited` puts a command under the per-User limit, decided before it is acknowledged. A command is declared with `SlashCommand::anyone`, `linked` or `admin`; the handlers of the last two receive the `UserId` they were admitted as, so no handler looks one up or finds it missing.

## Lookup

- `lookup/` is one deep module: `IsbnLookup` owns the source order, limits, deadline, provider clients and what is held in memory, and its handlers only translate.
