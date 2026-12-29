import type { MeetingSummary } from '@shelf/contract/model';
import { CLUB_TIME_ZONE } from '@shelf/shared';

const clubDay = (at: number) => new Intl.DateTimeFormat('en-CA', { timeZone: CLUB_TIME_ZONE }).format(at);

/** A Meeting stays until it ends or, with no end time, until the end of that day. */
function isStillOn(meeting: MeetingSummary, now: number): boolean {
  return meeting.ends_at ? now < Date.parse(meeting.ends_at) : clubDay(Date.parse(meeting.starts_at)) >= clubDay(now);
}

/** The next Meeting. A cancelled one still shows, with the next one that is not cancelled after it. */
export function nextMeetings(meetings: readonly MeetingSummary[], now: number): MeetingSummary[] {
  const [next, ...later] = meetings
    .filter((meeting) => isStillOn(meeting, now))
    .toSorted((a, b) => Date.parse(a.starts_at) - Date.parse(b.starts_at));
  if (!next) return [];
  if (!next.cancelled_at) return [next];
  const held = later.find((meeting) => !meeting.cancelled_at);
  return held ? [next, held] : [next];
}
