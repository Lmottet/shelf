---
status: accepted
---

# Discord content keeps one table per kind

**Context**: Songs, Birthdays, Triggers, Random replies and Command replies each have a table and a
Guild link table, and five modules that look alike.

**Decision**: They stay ten tables. What they share (the Guild scope, how a write reaches the bot,
the bot's cache) is shared in `discord::content`.

**Why**: Nothing treats them as one kind of thing: no endpoint lists across them and the bot holds
five lists. The alike code is handlers and wire types, which follow the contract and would stay.

## Considered Options

- **One entry table, a link table and a detail table per kind.** Rejected: seven tables and more SQL
  per write, new states to forbid (an entry with no detail, a Birthday shown in all Guilds, a delete
  that misses its kind), and a move of live private text where a mistake shows it in another Guild.
- **A `guild_ids` array on each content table.** Rejected: no foreign key, and removing a Guild would
  lock in the reverse of the lock order.

## Consequences

Worth reopening if something must treat every kind alike, such as a search or a change of scope
across them.
