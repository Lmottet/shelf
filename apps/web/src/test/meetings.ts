import { http, HttpResponse } from 'msw';

import { getGetMeetingUrl, getListMeetingsUrl } from '@shelf/contract';
import type { Meeting } from '@shelf/contract/model';

import { apiUrl, aProblem, problemResponse } from './api';

export function aMeeting(changes: Partial<Meeting> = {}): Meeting {
  const startsAt = changes.starts_at ?? '2020-01-14T18:00:00Z';
  // As the API would say of it, unless a test says otherwise.
  const isPast = Date.parse(startsAt) <= Date.now();
  return {
    has_started: isPast,
    is_over: isPast,
    id: '01936f7e-0000-7000-8000-0000000000d1',
    starts_at: startsAt,
    counts: { going: 0, not_going: 0, no_answer: 0 },
    references: [],
    going: [],
    not_going: [],
    no_answer: [],
    club: { id: 'c1', name: 'Les mardis' },
    can_manage: true,
    ...changes,
  };
}

/** Serves the Meetings `held` answers with, as the list and each of them. */
export function meetingReads(held: () => readonly Meeting[] = () => []) {
  return [
    http.get(apiUrl(getListMeetingsUrl()), () => HttpResponse.json(held())),
    http.get<{ id: string }>(apiUrl(getGetMeetingUrl(':id')), ({ params }) => {
      const meeting = held().find((one) => one.id === params.id);
      return meeting ? HttpResponse.json(meeting) : problemResponse(aProblem(404, 'not_found'));
    }),
  ];
}
