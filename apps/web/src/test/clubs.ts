import { http, HttpResponse } from 'msw';

import { getListAllBookClubsUrl, getListBookClubsUrl, getListOwnClubInvitationsUrl } from '@shelf/contract';
import type { BookClubSummary, ClubInvitation } from '@shelf/contract/model';

import { apiUrl } from './api';

export const aClubSummary = (overrides: Partial<BookClubSummary> = {}): BookClubSummary => ({
  id: 'c1',
  name: 'Les mardis',
  people: 3,
  organiser: false,
  ...overrides,
});

/** One Book club of which you are no Organiser, and nobody asking you into another. */
export function quietClubs() {
  return [
    http.get(apiUrl(getListBookClubsUrl()), () => HttpResponse.json([aClubSummary()] satisfies BookClubSummary[])),
    http.get(apiUrl(getListOwnClubInvitationsUrl()), () => HttpResponse.json([] satisfies ClubInvitation[])),
  ];
}

/** Admin mode opens on the Book clubs: none. */
export function adminClubReads() {
  return [http.get(apiUrl(getListAllBookClubsUrl()), () => HttpResponse.json([]))];
}
