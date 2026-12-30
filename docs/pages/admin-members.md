# Admin: members (`/admin/members`)

Shared rules are in [`shared.md`](shared.md).

## Purpose

Invite someone, pass the invitation on, and remove a member.

## How people reach it

The Members place in Admin mode.

## Data, ranked

1. **The members:** name (the email for someone who hasn't chosen one), email, the date they
   joined, and a mark on Admins. Sorted by name.
2. **Invitations still waiting:** email and the date invited, newest first. Accepted ones are the
   members, and revoked ones are not shown.

## Actions

- **Invite** an email address, in a dialog.
- **Copy message**, offered right after inviting and on every waiting invitation: Hexbound sends no
  email. The text, in your own language, holds the address of `/login` and says to sign in with the
  Google account for the invited email. You paste it wherever you like, and can change it there.
- **Revoke** a waiting invitation, without asking: the email can be invited again.
- **Remove** a member, never an Admin. It asks first, names the person and says:
  - deleted for good: their Library (with its Readings, Quotes, Tags and Loans), Reading goals,
    Meeting Answers and Tag Suggestions. Other members also lose the record of what they borrowed
    from them;
  - kept: books they added for everyone, and Loans other members made to them, under their name;
  - they can't sign in unless invited again, and would start with an empty Library.

## States

- **No invitation waiting:** that part offers to invite someone.
- **An email that can't be invited:** says whether it is already invited or already a member.
- **Not an email address:** says so under the field.
- **Revoking an invitation that was just accepted:** says so and refreshes the lists.
- **A refused removal** (they wrote blog posts, as a former Admin can have): says that their posts
  must be deleted first.

## In the address

Nothing.

## Endpoints

`POST /invitations` answers one `conflict` for both an address already invited and one that is a
member's: the page tells them apart from `GET /users` and `GET /invitations`, read again. The second
lists accepted and revoked Invitations too.
