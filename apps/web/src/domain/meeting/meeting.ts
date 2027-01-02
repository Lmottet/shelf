import type { MeetingSummary } from '@shelf/contract/model';

const bySoonest = (a: MeetingSummary, b: MeetingSummary) => Date.parse(a.starts_at) - Date.parse(b.starts_at);

/** The next Meeting. A cancelled one still shows, with the next one that is not cancelled after it. */
export function nextMeetings(meetings: readonly MeetingSummary[]): MeetingSummary[] {
  const [next, ...later] = meetings.filter((meeting) => !meeting.is_over).toSorted(bySoonest);
  if (!next) return [];
  if (!next.cancelled_at) return [next];
  const held = later.find((meeting) => !meeting.cancelled_at);
  return held ? [next, held] : [next];
}

/**
 * Upcoming soonest first, past newest first. The API lists them by whether they have started, so
 * they are regrouped here by whether they are over.
 */
export function byWhen(meetings: readonly MeetingSummary[]) {
  return {
    upcoming: meetings.filter((meeting) => !meeting.is_over).toSorted(bySoonest),
    past: meetings.filter((meeting) => meeting.is_over).toSorted((a, b) => bySoonest(b, a)),
  };
}
