import { useState, type ReactNode } from 'react';

import type { MeetingSummary } from '@shelf/contract/model';

import { byWhen } from '@/domain/meeting/meeting';
import { useMeetings } from '@/domain/meeting/queries';
import { useLanguage } from '@/libs/i18n';
import { formatMeetingDay } from '@/utils/format';

interface MeetingsSideListProps {
  upcomingTitle: string;
  pastTitle: string;
  /** One Meeting of the list, under its day. */
  entry: (meeting: MeetingSummary, day: string) => ReactNode;
}

/** The Meetings as a list showed them, upcoming then past, kept beside one of them. */
export function MeetingsSideList({ upcomingTitle, pastTitle, entry }: Readonly<MeetingsSideListProps>) {
  const language = useLanguage();
  const meetings = useMeetings();
  const [openedAt] = useState(() => Date.now());
  const { upcoming, past } = byWhen(meetings.data ?? [], openedAt);
  const section = (title: string, held: readonly MeetingSummary[]) =>
    held.length > 0 ? (
      <li>
        <h2 className='px-2 pt-2 pb-1 font-serif text-base font-semibold'>{title}</h2>
        <ul className='flex flex-col gap-1'>{held.map((meeting) => entry(meeting, formatMeetingDay(meeting.starts_at, language, openedAt)))}</ul>
      </li>
    ) : null;
  return (
    <>
      {section(upcomingTitle, upcoming)}
      {section(pastTitle, past)}
    </>
  );
}
