import { screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { describe, expect, it } from 'vitest';

import {
  getAcceptClubInvitationUrl,
  getGetBookClubUrl,
  getInviteToBookClubUrl,
  getListBookClubsUrl,
  getListInvitableUsersUrl,
  getListMeetingsUrl,
  getListOwnClubInvitationsUrl,
  getRenameBookClubUrl,
} from '@shelf/contract';
import type { BookClub } from '@shelf/contract/model';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { aClubSummary } from '@/test/clubs';
import { itemsHandler } from '@/test/library';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const me = aMe({ language: 'en' });
const bookClubAt = apiUrl(getGetBookClubUrl(':id'));
const listMeetingsAt = apiUrl(getListMeetingsUrl());
const listOwnClubInvitationsAt = apiUrl(getListOwnClubInvitationsUrl());
const acceptClubInvitationAt = apiUrl(getAcceptClubInvitationUrl('c2'));
const listInvitableUsersAt = apiUrl(getListInvitableUsersUrl('c1'));
const inviteToBookClubAt = apiUrl(getInviteToBookClubUrl('c1'));
const renameBookClubAt = apiUrl(getRenameBookClubUrl('c1'));
const listBookClubsAt = apiUrl(getListBookClubsUrl());

const NOTHING = { remove: false, appoint: false, demote: false };

const aClub = (overrides: Partial<BookClub> = {}): BookClub => ({
  id: 'c1',
  name: 'Les mardis',
  joined: true,
  organiser: false,
  can_manage: false,
  people: [
    { user: { id: me.id, display_name: 'Ada' }, organiser: false, allowed_to_organise: false, last_organiser: false, you_may: NOTHING },
    { user: { id: 'grace', display_name: 'Grace' }, organiser: true, allowed_to_organise: true, last_organiser: true, you_may: NOTHING },
  ],
  invitations: [],
  ...overrides,
});

function servesClub(club: BookClub) {
  server.use(
    meHandler(me),
    http.get(bookClubAt, () => HttpResponse.json(club)),
    http.get(listMeetingsAt, () => HttpResponse.json([])),
  );
}

describe('an invitation to a Book club', () => {
  it('says what joining opens, and is answered from Home', async () => {
    let asked = [{ club_id: 'c2', club_name: 'Polar', invited_by: 'Grace', people: ['Grace', 'Alan'] }];
    let isAccepted = false;
    server.use(
      meHandler(me),
      itemsHandler(),
      http.get(listOwnClubInvitationsAt, () => HttpResponse.json(asked)),
      http.post(acceptClubInvitationAt, () => {
        isAccepted = true;
        asked = [];
        return new HttpResponse(null, { status: 204 });
      }),
    );
    const { user } = renderApp('/', en);

    const card = await screen.findByRole('region', { name: 'Grace invites you to Polar' });
    expect(card).toHaveTextContent('everyone in it can see your library');
    await user.click(within(card).getByRole('button', { name: 'Join' }));

    await waitFor(() => {
      expect(screen.queryByRole('region', { name: 'Grace invites you to Polar' })).not.toBeInTheDocument();
    });
    expect(isAccepted).toBe(true);
  });
});

describe('the page of a Book club', () => {
  it('lets someone who does not organise only leave', async () => {
    servesClub(aClub());
    renderApp('/clubs/c1', en);

    await screen.findByRole('heading', { level: 1, name: 'Les mardis' });
    expect(screen.getByRole('button', { name: 'Leave the club' })).toBeEnabled();
    for (const name of ['Rename', 'Delete the club', 'Remove Grace']) {
      expect(screen.queryByRole('button', { name })).not.toBeInTheDocument();
    }
    expect(screen.queryByLabelText('Invite someone')).not.toBeInTheDocument();
  });

  it('tells its last Organiser why they can neither leave nor stop', async () => {
    servesClub(
      aClub({
        organiser: true,
        can_manage: true,
        people: [
          {
            user: { id: me.id, display_name: 'Ada' },
            organiser: true,
            allowed_to_organise: true,
            last_organiser: true,
            you_may: { ...NOTHING, demote: true },
          },
        ],
      }),
    );
    server.use(http.get(listInvitableUsersAt, () => HttpResponse.json([])));
    renderApp('/clubs/c1', en);

    expect(await screen.findByText(/You’re its only organiser/)).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Leave the club' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Remove Ada as organiser' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Delete the club' })).toBeVisible();
  });

  it('lets an Organiser invite someone', async () => {
    const sent: unknown[] = [];
    const club = aClub({ organiser: true, can_manage: true });
    servesClub(club);
    server.use(
      http.get(listInvitableUsersAt, () => HttpResponse.json([{ id: 'alan', display_name: 'Alan' }])),
      http.post(inviteToBookClubAt, async ({ request }) => {
        sent.push(await request.json());
        return HttpResponse.json(club);
      }),
    );
    const { user } = renderApp('/clubs/c1', en);

    await screen.findByRole('option', { name: 'Alan' });
    await user.selectOptions(screen.getByLabelText('Invite someone'), 'alan');
    await user.click(screen.getByRole('button', { name: 'Invite' }));

    await waitFor(() => {
      expect(sent).toEqual([{ user_id: 'alan' }]);
    });
  });
});

describe('naming a Book club', () => {
  it('forgets a refusal once the dialog is closed', async () => {
    servesClub(aClub({ can_manage: true }));
    const refusal = aProblem(403, 'forbidden');
    server.use(http.patch(renameBookClubAt, () => problemResponse(refusal)));
    const { user } = renderApp('/clubs/c1', en);

    await user.click(await screen.findByRole('button', { name: 'Rename' }));
    await user.click(screen.getByRole('button', { name: 'Save' }));
    await screen.findByRole('alert');
    await user.click(screen.getByRole('button', { name: 'Cancel' }));
    await user.click(screen.getByRole('button', { name: 'Rename' }));

    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe('the Circle page', () => {
  it('says what a Circle is to someone in no Book club', async () => {
    server.use(
      meHandler(me),
      http.get(listBookClubsAt, () => HttpResponse.json([])),
    );
    renderApp('/circle', en);

    expect(await screen.findByText(/the people in a book club with you/)).toBeVisible();
    expect(screen.getByRole('link', { name: 'See book clubs' })).toHaveAttribute('href', '/meetings');
  });

  it('is shown to someone in one', async () => {
    server.use(
      meHandler(me),
      http.get(listBookClubsAt, () => HttpResponse.json([aClubSummary()])),
    );
    renderApp('/circle', en);

    expect(await screen.findByRole('searchbox')).toBeInTheDocument();
  });
});
