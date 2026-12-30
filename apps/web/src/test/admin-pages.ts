import { http, HttpResponse } from 'msw';

import {
  getGetAuthorUrl,
  getGetEditionUrl,
  getGetSeriesUrl,
  getListInvitationsUrl,
  getListPendingSuggestionsUrl,
  getListTagsUrl,
  getListUsersUrl,
} from '@shelf/contract';

import { apiUrl } from './api';

/** The Meeting’s is the day of `aMeeting()` (`./meetings`), which its page must be served. */
const id = '01936f7e-0000-7000-8000-0000000000d1';

/** No Tag and no Suggestion: every tab of the Catalogue counts the waiting ones. */
export function quietTags() {
  return [
    http.get(apiUrl(getListTagsUrl()), () => HttpResponse.json([])),
    http.get(apiUrl(getListPendingSuggestionsUrl()), () => HttpResponse.json([])),
  ];
}

/** No member and no Invitation: what Members reads, where a test is about the frame around it. */
export function quietMembers() {
  return [http.get(apiUrl(getListUsersUrl()), () => HttpResponse.json([])), http.get(apiUrl(getListInvitationsUrl()), () => HttpResponse.json([]))];
}

/** The book, the Author and the Series of `adminPages`, and of any other address of theirs. */
export function adminCatalogueReads() {
  const book = { id, title: 'Tehanu', authors: [], series: [], format: 'physical', source: 'manual', is_manual: true, admin_locked: false };
  return [
    http.get(apiUrl(getGetEditionUrl(':id')), () => HttpResponse.json(book)),
    http.get(apiUrl(getGetAuthorUrl(':id')), () => HttpResponse.json({ id, name: 'Ursula K. Le Guin', editions: [] })),
    http.get(apiUrl(getGetSeriesUrl(':id')), () => HttpResponse.json({ id, name: 'Terremer', rows: [] })),
  ];
}

/** Every Admin address with a page of its own, but Discord's, with its title in each language. */
export const adminPages = [
  { path: '/admin/meetings', fr: 'Rencontres', en: 'Meetings' },
  { path: '/admin/meetings/new', fr: 'Nouvelle rencontre', en: 'New meeting' },
  { path: `/admin/meetings/${id}`, fr: 'Mardi 14 janvier 2020', en: 'Tuesday, January 14, 2020' },
  { path: '/admin/blog', fr: 'Blog', en: 'Blog' },
  // Its title is the one of `aPost()` (`./blog`), which its page must be served.
  { path: `/admin/blog/${id}`, fr: 'Winter reads', en: 'Winter reads' },
  { path: '/admin/catalogue/books', fr: 'Catalogue', en: 'Catalogue' },
  { path: `/admin/catalogue/books/${id}`, fr: 'Tehanu', en: 'Tehanu' },
  { path: '/admin/catalogue/authors', fr: 'Catalogue', en: 'Catalogue' },
  { path: `/admin/catalogue/authors/${id}`, fr: 'Ursula K. Le Guin', en: 'Ursula K. Le Guin' },
  { path: '/admin/catalogue/series', fr: 'Catalogue', en: 'Catalogue' },
  { path: `/admin/catalogue/series/${id}`, fr: 'Terremer', en: 'Terremer' },
  { path: '/admin/catalogue/tags', fr: 'Catalogue', en: 'Catalogue' },
  { path: '/admin/catalogue/suggestions', fr: 'Catalogue', en: 'Catalogue' },
  { path: '/admin/members', fr: 'Membres', en: 'Members' },
] as const;
