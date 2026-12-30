import type { Meeting, MeetingChanges, MeetingReference, NewMeeting } from '@shelf/contract/model';

import { authorNames } from '@/domain/edition/author-names';
import { fromClubTime, toClubTime } from '@/utils/club-time';

/** A book or a Series of the Meeting, as the form lists it. */
export type ChosenReference =
  { kind: 'edition'; id: string; name: string; authors: string; coverUrl?: string | null } | { kind: 'series'; id: string; name: string };

/** The form of a Meeting: days and times as the club's clock reads them. */
export interface MeetingValues {
  date: string;
  time: string;
  /** Empty for an end the same day. */
  endDate: string;
  endTime: string;
  place: string;
  link: string;
  description: string;
  references: ChosenReference[];
}

export const MAX_REFERENCES = 10;

export function chosen(reference: MeetingReference): ChosenReference {
  if (reference.kind === 'series') return { kind: 'series', id: reference.series.id, name: reference.series.name };
  const { edition } = reference;
  return { kind: 'edition', id: edition.id, name: edition.title, authors: authorNames(edition.authors), coverUrl: edition.cover_url };
}

export function valuesOf(meeting?: Meeting): MeetingValues {
  const [date = '', time = ''] = meeting ? toClubTime(meeting.starts_at).split('T') : [];
  const [endDay = '', endTime = ''] = meeting?.ends_at ? toClubTime(meeting.ends_at).split('T') : [];
  return {
    date,
    time,
    endDate: endDay === date ? '' : endDay,
    endTime,
    place: meeting?.place ?? '',
    link: meeting?.link ?? '',
    description: meeting?.description ?? '',
    references: meeting?.references.map((reference) => chosen(reference)) ?? [],
  };
}

/** Four digits of year: a date field takes more, which is no instant. */
export const isDay = (day: string) => /^\d{4}-\d{2}-\d{2}$/.test(day);

/** The instant typed, once both its parts are. */
export function instantOf(day: string, time: string): string | null {
  return time && isDay(day) ? fromClubTime(`${day}T${time}`) : null;
}

export const endOf = ({ date, endDate, endTime }: MeetingValues) => instantOf(endDate || date, endTime);

export function isWebAddress(link: string): boolean {
  return /^https?:\/\/[^\s/]/i.test(link) && !/\s/.test(link) && URL.canParse(link);
}

/** What the API is sent for a form that passed its rules. */
export function inputOf(values: MeetingValues) {
  return {
    starts_at: fromClubTime(`${values.date}T${values.time}`),
    ends_at: endOf(values),
    place: values.place.trim() || null,
    link: values.link.trim() || null,
    description: values.description.trim() || null,
    references: values.references.map(({ kind, id }) => ({ kind, id })),
  } satisfies NewMeeting;
}

/**
 * Only what was changed from `held`: a field resent as it was could undo another Admin's change, or
 * tell the group of a new time that is not one.
 */
export function changesOf(held: MeetingValues, typed: MeetingValues): MeetingChanges {
  const before: Record<string, unknown> = inputOf(held);
  const changed = Object.entries(inputOf(typed)).filter(([key, value]) => JSON.stringify(value) !== JSON.stringify(before[key]));
  return Object.fromEntries(changed);
}
