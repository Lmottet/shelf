import { useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';

import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { byWhen } from '@/domain/meeting/meeting';
import { useMeetings } from '@/domain/meeting/queries';
import { useLanguage } from '@/libs/i18n';
import { formatMeetingDay } from '@/utils/format';

/** The Meetings as the list showed them, kept beside one of them. */
export function MeetingsBeside() {
  const { t } = useTranslation(['meetings', 'meetingView']);
  const language = useLanguage();
  const meetings = useMeetings();
  const [openedAt] = useState(() => Date.now());
  const { upcoming, past } = byWhen(meetings.data ?? [], openedAt);
  const note = (meeting: MeetingSummary) => {
    if (meeting.cancelled_at) return t('meetingView:cancelled');
    if (!meeting.my_answer) return null;
    return t(meeting.my_answer === 'going' ? 'youGo' : 'youSkip');
  };
  const entry = (meeting: MeetingSummary) => (
    <BesideEntry
      key={meeting.id}
      to='/meetings/$meetingId'
      params={{ meetingId: meeting.id }}
      replace
      plain
      heading={formatMeetingDay(meeting.starts_at, language, openedAt)}
      subtitle={meeting.place ?? undefined}
      note={note(meeting)}
    />
  );
  const section = (title: string, held: readonly MeetingSummary[]) =>
    held.length > 0 ? (
      <li>
        <h2 className='px-2 pt-2 pb-1 font-serif text-base font-semibold'>{title}</h2>
        <ul className='flex flex-col gap-1'>{held.map((meeting) => entry(meeting))}</ul>
      </li>
    ) : null;
  return (
    <>
      {section(t('upcoming'), upcoming)}
      {section(t('past'), past)}
    </>
  );
}
