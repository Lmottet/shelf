import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';

import { MeetingBooks } from '@/features/meeting-view/MeetingBooks';
import { MeetingPlace } from '@/features/meeting-view/MeetingPlace';
import { YourAnswer } from '@/features/meeting-view/YourAnswer';
import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';
import { formatMeetingDay, formatMeetingTimes } from '@/utils/format';

/** The id of a card's date link, where focus goes back to. */
export const meetingLinkId = (id: string) => `meeting-${id}`;

/** One Meeting of the list: when, where, what it discusses, how many go and your Answer. */
export function MeetingCard({
  meeting,
  now,
  onOpen,
  isInClubPage = false,
}: Readonly<{ meeting: MeetingSummary; now: number; onOpen?: (linkId: string) => void; isInClubPage?: boolean }>) {
  const { t } = useTranslation(['meetings', 'meetingView']);
  const language = useLanguage();
  const isCancelled = Boolean(meeting.cancelled_at);
  const { going } = meeting.counts;
  const linkId = meetingLinkId(meeting.id);
  return (
    <li className='flex flex-col gap-3 rounded-2xl border bg-card p-3.5 shadow-sm sm:flex-row sm:justify-between sm:gap-5 sm:p-5'>
      <div className='flex min-w-0 flex-col items-start gap-1.5'>
        <h3 className='max-w-full text-lg leading-snug font-semibold wrap-anywhere'>
          <Link
            id={linkId}
            to='/meetings/$meetingId'
            params={{ meetingId: meeting.id }}
            onClick={() => {
              onOpen?.(linkId);
            }}
            className={cn('block rounded-sm touch-link focus-ring hover:underline', isCancelled && 'line-through')}
          >
            {formatMeetingDay(meeting.starts_at, language, now)}
          </Link>
        </h3>
        {isInClubPage ? null : <p className='text-sm font-medium wrap-anywhere text-muted-foreground'>{meeting.club.name}</p>}
        {isCancelled ? <p className='text-sm font-semibold text-destructive'>{t('meetingView:cancelled')}</p> : null}
        <p className='tabular text-sm'>{formatMeetingTimes(meeting.starts_at, meeting.ends_at, language, now)}</p>
        <MeetingPlace meeting={meeting} />
        <MeetingBooks references={meeting.references} stacked />
        <p className='tabular text-sm text-muted-foreground'>{going > 0 ? t('goingCount', { count: going }) : t('nobodyGoing')}</p>
      </div>
      <YourAnswer meeting={meeting} className='shrink-0 sm:max-w-56 sm:items-end' />
    </li>
  );
}
