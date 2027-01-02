import { http, HttpResponse } from 'msw';

import {
  getGetAuthorUrl,
  getGetEditionHoldersUrl,
  getGetEditionUrl,
  getGetLibraryBadgesUrl,
  getGetLibraryStatsUrl,
  getGetMeetingUrl,
  getGetOwnDiscordLinkUrl,
  getGetSeriesUrl,
  getListLibrariesUrl,
  getListReadingNowUrl,
  getViewLibraryUrl,
} from '@shelf/contract';
import type { Meeting } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from './api';
import { noBadges, noStats } from './home';
import { anItem } from './library';
import { aLibraryView } from './member-library';

const bookId = '01936f7e-0000-7000-8000-0000000000b1';
const authorId = '01936f7e-0000-7000-8000-0000000000a1';
const seriesId = '01936f7e-0000-7000-8000-0000000000e1';
const meetingId = '01936f7e-0000-7000-8000-0000000000c1';

/** Every member address but `/profile`, which has a page of its own, with its title in each language. */
export const memberPages = [
  { path: '/', fr: 'En cours', en: 'Reading' },
  { path: '/library', fr: 'Ma bibliothèque', en: 'My library' },
  { path: '/library/wishlist', fr: 'Ma bibliothèque', en: 'My library' },
  { path: '/library/loans', fr: 'Ma bibliothèque', en: 'My library' },
  { path: '/library/quotes', fr: 'Ma bibliothèque', en: 'My library' },
  { path: '/library/add', fr: 'Ajouter un livre', en: 'Add a book' },
  { path: '/library/add/manual', fr: 'Ajouter à la main', en: 'Add by hand' },
  // A book is headed by its own title: `quietBook` answers for this one.
  { path: `/books/${bookId}`, fr: 'Kindred', en: 'Kindred' },
  // An Author and a Series are headed by their names: `quietBook` answers for these too.
  { path: `/authors/${authorId}`, fr: 'Octavia Butler', en: 'Octavia Butler' },
  { path: `/series/${seriesId}`, fr: 'Patternist', en: 'Patternist' },
  { path: '/circle', fr: 'Cercle', en: 'Circle' },
  { path: '/libraries/01936f7e-0000-7000-8000-000000000002', fr: 'Grace', en: 'Grace' },
  { path: '/libraries/01936f7e-0000-7000-8000-000000000002/wishlist', fr: 'Grace', en: 'Grace' },
  { path: '/libraries/01936f7e-0000-7000-8000-000000000002/stats', fr: 'Grace', en: 'Grace' },
  { path: '/meetings', fr: 'Clubs de lecture', en: 'Book clubs' },
  // A Meeting is headed by its date: `quietMeeting` answers for this one.
  { path: `/meetings/${meetingId}`, fr: 'Samedi 15 janvier 2000', en: 'Saturday, January 15, 2000' },
  { path: '/stats', fr: 'Statistiques', en: 'Stats' },
] as const;

/** `GET /me/discord-link` for a User with no link, which `/profile` asks for. */
export const noDiscordLink = () => http.get(apiUrl(getGetOwnDiscordLinkUrl()), () => problemResponse(aProblem(404, 'not_found')));

/** The book of `memberPages`, which nobody has, and its Author and Series, with no book. */
export function quietBook() {
  const edition = { ...anItem('Kindred').edition, id: bookId };
  const editionUrl = apiUrl(getGetEditionUrl(bookId));
  const holdersUrl = apiUrl(getGetEditionHoldersUrl(bookId));
  return [
    http.get(apiUrl(getGetAuthorUrl(authorId)), () => HttpResponse.json({ id: authorId, name: 'Octavia Butler', editions: [] })),
    http.get(apiUrl(getGetSeriesUrl(seriesId)), () => HttpResponse.json({ id: seriesId, name: 'Patternist', rows: [] })),
    http.get(editionUrl, () => HttpResponse.json(edition)),
    http.get(holdersUrl, () => HttpResponse.json({ owners: [], others: [], same_tome: [] })),
  ];
}

/** The Meeting of `memberPages`, long past, with nothing to discuss and nobody going. */
export function quietMeeting() {
  const meeting = {
    id: meetingId,
    starts_at: '2000-01-15T17:00:00Z',
    has_started: true,
    is_over: true,
    counts: { going: 0, not_going: 0, no_answer: 0 },
    references: [],
    going: [],
    not_going: [],
    club: { id: 'c1', name: 'Les mardis' },
    can_manage: true,
  } satisfies Meeting;
  const meetingUrl = apiUrl(getGetMeetingUrl(meetingId));
  return [http.get(meetingUrl, () => HttpResponse.json(meeting))];
}

/** The Circle and the Library of `memberPages`, with nothing in them but one book. */
export function quietGroup() {
  const view = aLibraryView('Grace', [anItem('Kindred')]);
  return [
    http.get(apiUrl(getListLibrariesUrl()), () => HttpResponse.json([view.library])),
    http.get(apiUrl(getListReadingNowUrl()), () => HttpResponse.json([])),
    http.get(apiUrl(getViewLibraryUrl(':id')), () => HttpResponse.json(view)),
    http.get(apiUrl(getGetLibraryStatsUrl(':id')), () => HttpResponse.json(noStats)),
    http.get(apiUrl(getGetLibraryBadgesUrl(':id')), () => HttpResponse.json(noBadges)),
  ];
}
