import { http, HttpResponse } from 'msw';

import { getGetMeetingUrl, getGetOwnLibraryBadgesUrl, getGetOwnLibraryStatsUrl, getListLibraryItemsUrl, getListMeetingsUrl } from '@shelf/contract';
import type { LibraryBadges, LibraryStats, Meeting, MeetingSummary } from '@shelf/contract/model';

import { apiUrl } from './api';

export const noStats: LibraryStats = {
  books_finished: 0,
  pages_read: 0,
  abandoned: 0,
  finished_without_page_count: 0,
  chapters_read: 0,
  minutes_listened: 0,
  finished_without_chapter_count: 0,
  finished_without_duration: 0,
  loans_given: 0,
  formats: [],
  top_tags: [],
  active_years: [],
};

export const noBadges: LibraryBadges = { streak: { current: 0, longest: 0 }, badges: [] };

export const statsHandler = (stats: Partial<LibraryStats> = {}) =>
  http.get(apiUrl(getGetOwnLibraryStatsUrl()), () => HttpResponse.json({ ...noStats, ...stats }));

export const badgesHandler = (badges: Partial<LibraryBadges> = {}) =>
  http.get(apiUrl(getGetOwnLibraryBadgesUrl()), () => HttpResponse.json({ ...noBadges, ...badges }));

/** The Meetings listed, and each readable with who is going. */
export function meetingHandlers(meetings: () => MeetingSummary[] = () => [], going: string[] = []) {
  return [
    http.get(apiUrl(getListMeetingsUrl()), () => HttpResponse.json(meetings())),
    http.get<{ id: string }>(apiUrl(getGetMeetingUrl(':id')), ({ params }) =>
      HttpResponse.json({
        ...meetings().find((meeting) => meeting.id === params.id),
        going: going.map((name) => ({ set_by_admin: false, user: { id: name, display_name: name } })),
        not_going: [],
      } as Meeting),
    ),
  ];
}

/** What Home asks for, with nothing to show. */
export function quietHome() {
  return [http.get(apiUrl(getListLibraryItemsUrl()), () => HttpResponse.json([])), ...meetingHandlers(), statsHandler(), badgesHandler()];
}
