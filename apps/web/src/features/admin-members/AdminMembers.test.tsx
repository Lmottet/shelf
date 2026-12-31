import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it, vi } from 'vitest';

import {
  getChangeUserEmailUrl,
  getCreateInvitationUrl,
  getDisableUserUrl,
  getListInvitationsUrl,
  getListUsersUrl,
  getRemoveUserUrl,
  getRevokeInvitationUrl,
} from '@shelf/contract';
import type { Invitation, UserSummary } from '@shelf/contract/model';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const usersUrl = apiUrl(getListUsersUrl());
const userUrl = apiUrl(getRemoveUserUrl(':id'));
const invitationsUrl = apiUrl(getListInvitationsUrl());
const newInvitationUrl = apiUrl(getCreateInvitationUrl());
const invitationUrl = apiUrl(getRevokeInvitationUrl(':id'));
const en = { languages: ['en'] };
const asAdmin = () => meHandler(aMe({ language: 'en', role: 'admin' }));

const aUser = (n: number, overrides: Partial<UserSummary> = {}): UserSummary => ({
  id: `01936f7e-0000-7000-8000-00000000000${String(n)}`,
  email: `member${String(n)}@example.com`,
  display_name: null,
  role: 'member',
  created_at: '2026-03-10T12:00:00Z',
  disabled: false,
  awaiting_sign_in: false,
  ...overrides,
});

const anInvitation = (n: number, email: string, status: Invitation['status'] = 'pending'): Invitation => ({
  id: `01936f7e-0000-7000-8000-0000000000e${String(n)}`,
  email,
  status,
  invited_at: '2026-04-02T12:00:00Z',
});

const ada = aUser(1, { email: 'ada@example.com', display_name: 'Ada', role: 'admin' });
const zoe = aUser(2, { email: 'zoe@example.com', display_name: 'Zoé' });

/** The two lists, as they are now: a test changes them, or a handler of its own does. */
function api(users: UserSummary[] = [zoe, ada], invitations: Invitation[] = [anInvitation(1, 'new@example.com')]) {
  const lists = { users, invitations };
  server.use(
    asAdmin(),
    http.get(usersUrl, () => HttpResponse.json(lists.users)),
    http.get(invitationsUrl, () => HttpResponse.json(lists.invitations)),
  );
  return lists;
}

const members = async () => within(await screen.findByRole('list', { name: 'Members' })).getAllByRole('listitem');
/** The row of the member at this place in the list. */
async function memberAt(place: number) {
  const rows = await members();
  const row = rows.at(place);
  if (!row) throw new Error(`No member at ${String(place)}`);
  return row;
}

const clipboard = () => vi.spyOn(navigator.clipboard, 'writeText');
const message = `You can join Hexbound: go to ${globalThis.location.origin}/login and sign in with the Google account for new@example.com.`;

type User = ReturnType<typeof renderApp>['user'];

async function invite(user: User, typed: string) {
  await user.click(await screen.findByRole('button', { name: 'Invite' }));
  const dialog = await screen.findByRole('dialog');
  if (typed) await user.type(within(dialog).getByLabelText('Email address'), typed);
  await user.click(within(dialog).getByRole('button', { name: 'Invite' }));
  return dialog;
}

describe('the lists', () => {
  it('shows the members by name, the email for one without a name, and marks Admins', async () => {
    api([zoe, aUser(3, { email: 'bob@example.com' }), ada]);
    renderApp('/admin/members', en);

    const rows = await members();

    expect(rows.map((row) => row.textContent)).toEqual([
      expect.stringContaining('AdaAdminada@example.com'),
      expect.stringContaining('bob@example.com'),
      expect.stringContaining('Zoé'),
    ]);
    expect(rows[0]).toHaveTextContent('Joined March 10, 2026');
    expect(within(await memberAt(1)).getAllByText('bob@example.com')).toHaveLength(1);
    expect(within(await memberAt(0)).queryByRole('button', { name: /Remove/ })).not.toBeInTheDocument();
  });

  it('shows only the Invitations still waiting', async () => {
    api(undefined, [
      anInvitation(1, 'new@example.com'),
      anInvitation(2, 'in@example.com', 'accepted'),
      anInvitation(3, 'out@example.com', 'revoked'),
    ]);
    renderApp('/admin/members', en);

    expect(await screen.findByText('new@example.com')).toBeInTheDocument();
    expect(screen.getByText('Invited April 2, 2026')).toBeInTheDocument();
    expect(screen.queryByText('in@example.com')).not.toBeInTheDocument();
    expect(screen.queryByText('out@example.com')).not.toBeInTheDocument();
  });

  it('offers to invite, once, when nobody is waiting', async () => {
    api(undefined, []);
    renderApp('/admin/members', en);

    expect(await screen.findByText('No invitation is waiting.')).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: 'Invite' })).toHaveLength(1);
  });

  it('keeps the members when the Invitations cannot be read', async () => {
    api();
    server.use(http.get(invitationsUrl, () => problemResponse(aProblem(403, 'forbidden'))));
    renderApp('/admin/members', en);

    expect(await members()).toHaveLength(2);
    expect(await screen.findByRole('button', { name: 'Try again' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Invite' })).toBeInTheDocument();
  });
});

describe('inviting', () => {
  it('invites, then gives the message to copy', async () => {
    const lists = api(undefined, []);
    let sent: unknown;
    server.use(
      http.post(newInvitationUrl, async ({ request }) => {
        sent = await request.json();
        const made = anInvitation(1, 'new@example.com');
        lists.invitations = [made];
        return HttpResponse.json(made, { status: 201 });
      }),
    );
    const { user } = renderApp('/admin/members', en);
    const write = clipboard();

    const dialog = await invite(user, ' New@Example.com ');

    expect(await within(dialog).findByText(message)).toBeInTheDocument();
    expect(sent).toEqual({ email: 'New@Example.com' });
    await user.click(within(dialog).getByRole('button', { name: 'Copy message' }));
    expect(write).toHaveBeenCalledWith(message);
    expect(await within(dialog).findByText('Message copied')).toBeInTheDocument();

    await user.click(within(dialog).getByRole('button', { name: 'Close' }));
    expect(await screen.findByRole('button', { name: 'Revoke the invitation for new@example.com' })).toBeInTheDocument();
  });

  it.each([
    ['ZOE@example.com', 'This person is already a member.'],
    ['new@example.com', 'This address is already invited.'],
    ['other@example.com', 'This address is already invited or belongs to a member.'],
  ])('says why %s cannot be invited', async (email, said) => {
    api();
    server.use(http.post(newInvitationUrl, () => problemResponse(aProblem(409, 'conflict'))));
    const { user } = renderApp('/admin/members', en);

    const dialog = await invite(user, email);

    expect(await within(dialog).findByText(said)).toBeInTheDocument();
    expect(within(dialog).getByLabelText('Email address')).toHaveValue(email);
  });

  it('says under the field that it is not an email address, or that one is needed', async () => {
    api();
    server.use(http.post(newInvitationUrl, () => problemResponse(aProblem(422, 'validation'))));
    const { user } = renderApp('/admin/members', en);

    const dialog = await invite(user, '');
    expect(await within(dialog).findByText('Enter an email address.')).toBeInTheDocument();

    await user.type(within(dialog).getByLabelText('Email address'), 'nope');
    await user.click(within(dialog).getByRole('button', { name: 'Invite' }));
    expect(await within(dialog).findByText('That isn’t an email address.')).toBeInTheDocument();
  });
});

describe('a waiting Invitation', () => {
  it('gives its message again, shown to copy by hand when the browser refuses', async () => {
    api();
    const { user } = renderApp('/admin/members', en);
    const write = clipboard().mockRejectedValue(new Error('denied'));

    await user.click(await screen.findByRole('button', { name: 'Copy message for new@example.com' }));

    expect(write).toHaveBeenCalledWith(message);
    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(screen.getByText('Couldn’t copy: select the message and copy it yourself.')).toBeInTheDocument();
  });

  it('is revoked without asking', async () => {
    const lists = api();
    server.use(
      http.delete(invitationUrl, () => {
        lists.invitations = [];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/admin/members', en);

    await user.click(await screen.findByRole('button', { name: 'Revoke the invitation for new@example.com' }));

    expect(await screen.findByText('No invitation is waiting.')).toBeInTheDocument();
  });

  it.each([
    [true, 'new@example.com has just accepted: they’re a member now.'],
    [false, 'The invitation for new@example.com is no longer waiting.'],
  ])('that lapsed meanwhile (accepted: %s) is said, and the lists read again', async (hasJoined, said) => {
    const lists = api();
    server.use(
      http.delete(invitationUrl, () => {
        lists.invitations = [];
        if (hasJoined) lists.users = [...lists.users, aUser(3, { email: 'new@example.com' })];
        return problemResponse(aProblem(404, 'not_found'));
      }),
    );
    const { user } = renderApp('/admin/members', en);

    await user.click(await screen.findByRole('button', { name: 'Revoke the invitation for new@example.com' }));

    expect(await screen.findByText(said)).toBeInTheDocument();
    expect(await members()).toHaveLength(hasJoined ? 3 : 2);
    expect(screen.getByText('No invitation is waiting.')).toBeInTheDocument();
  });
});

describe('removing a member', () => {
  it('asks first, saying what goes and what stays, then removes', async () => {
    const lists = api();
    const removed: unknown[] = [];
    server.use(
      http.delete(userUrl, ({ params }) => {
        removed.push(params['id']);
        lists.users = [ada];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/admin/members', en);

    await user.click(await screen.findByRole('button', { name: 'Remove Zoé' }));
    const dialog = await screen.findByRole('alertdialog', { name: 'Remove Zoé?' });
    expect(dialog).toHaveTextContent('Deleted for good: their library');
    expect(dialog).toHaveTextContent('Kept: books they added for everyone');
    expect(removed).toEqual([]);
    await user.click(within(dialog).getByRole('button', { name: 'Remove' }));

    await waitFor(async () => {
      expect(await members()).toHaveLength(1);
    });
    expect(removed).toEqual([zoe.id]);
  });

  it('says on the row that their blog posts must go first', async () => {
    api();
    server.use(http.delete(userUrl, () => problemResponse(aProblem(409, 'user_has_blog_posts'))));
    const { user } = renderApp('/admin/members', en);

    await user.click(await screen.findByRole('button', { name: 'Remove Zoé' }));
    await user.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Remove' }));

    const row = await memberAt(1);
    expect(await within(row).findByRole('alert')).toHaveTextContent('blog posts');
  });
});

const disabledUrl = apiUrl(getDisableUserUrl(':id'));
const emailUrl = apiUrl(getChangeUserEmailUrl(':id'));

describe('disabling a member', () => {
  it('asks first, then marks them, and enables them again in one press', async () => {
    const lists = api();
    server.use(
      http.put(disabledUrl, () => {
        lists.users = [{ ...zoe, disabled: true }, ada];
        return new HttpResponse(null, { status: 204 });
      }),
      http.delete(disabledUrl, () => {
        lists.users = [zoe, ada];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/admin/members', en);

    await user.click(await screen.findByRole('button', { name: 'Disable Zoé' }));
    const dialog = await screen.findByRole('alertdialog', { name: 'Disable Zoé?' });
    expect(dialog).toHaveTextContent('Nothing is deleted');
    await user.click(within(dialog).getByRole('button', { name: 'Disable' }));

    const enable = await screen.findByRole('button', { name: 'Enable Zoé' });
    expect(await memberAt(1)).toHaveTextContent('Disabled');
    await user.click(enable);

    expect(await screen.findByRole('button', { name: 'Disable Zoé' })).toBeInTheDocument();
  });

  it('is not offered on an Admin', async () => {
    api();
    renderApp('/admin/members', en);

    const row = await memberAt(0);

    expect(within(row).queryByRole('button')).not.toBeInTheDocument();
  });
});

describe('changing the email of a member', () => {
  it('changes it, then offers the message to pass on while they are awaited', async () => {
    const lists = api(undefined, []);
    let sent: unknown;
    server.use(
      http.put(emailUrl, async ({ request }) => {
        sent = await request.json();
        lists.users = [{ ...zoe, email: 'new@example.com', awaiting_sign_in: true }, ada];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/admin/members', en);
    const write = clipboard();

    await user.click(await screen.findByRole('button', { name: 'Change the email of Zoé' }));
    const dialog = await screen.findByRole('dialog', { name: 'Change the email of Zoé' });
    await user.type(within(dialog).getByLabelText('New email address'), ' new@example.com ');
    await user.click(within(dialog).getByRole('button', { name: 'Change' }));

    await waitFor(() => {
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });
    expect(sent).toEqual({ email: 'new@example.com' });
    expect(await memberAt(1)).toHaveTextContent('Waiting for their new sign-in');
    await user.click(screen.getByRole('button', { name: 'Copy message for new@example.com' }));
    expect(write).toHaveBeenCalledWith(
      `You can sign in to Hexbound again: go to ${globalThis.location.origin}/login and sign in with the Google account for new@example.com.`,
    );
  });

  it.each([
    [409, 'email_of_user', 'This address belongs to another member.'],
    [409, 'email_invited', 'This address is invited: revoke the invitation first.'],
    [422, 'validation', 'That isn’t an email address.'],
  ])('says why it was refused (%s %s)', async (status, code, said) => {
    api();
    server.use(http.put(emailUrl, () => problemResponse(aProblem(status, code))));
    const { user } = renderApp('/admin/members', en);

    await user.click(await screen.findByRole('button', { name: 'Change the email of Zoé' }));
    const dialog = await screen.findByRole('dialog');
    await user.type(within(dialog).getByLabelText('New email address'), 'x@example.com');
    await user.click(within(dialog).getByRole('button', { name: 'Change' }));

    expect(await within(dialog).findByText(said)).toBeInTheDocument();
  });
});
