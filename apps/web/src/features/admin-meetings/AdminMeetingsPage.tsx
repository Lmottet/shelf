import { useId, useState } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { useReturnFocus } from '@/capabilities/navigation/beside/use-return-focus';
import { EmptyState } from '@/components/feedback/EmptyState';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { byWhen } from '@/domain/meeting/meeting';
import { useMeetings } from '@/domain/meeting/queries';
import { MeetingPlace } from '@/features/meeting-view/MeetingPlace';
import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';
import { formatMeetingDay, formatMeetingTimes } from '@/utils/format';

import { AdminMeetingsBeside } from './AdminMeetingsBeside';
import { ReferenceNames } from './ReferenceNames';

interface ListProps {
  meetings: readonly MeetingSummary[];
  now: number;
  onOpen: (linkId: string) => void;
}

function Row({ meeting, now, onOpen }: Readonly<{ meeting: MeetingSummary; now: number; onOpen: ListProps['onOpen'] }>) {
  const { t } = useTranslation(['adminMeetings', 'meetingView']);
  const language = useLanguage();
  const linkId = `meeting-${meeting.id}`;
  const isCancelled = Boolean(meeting.cancelled_at);
  const { going, not_going: notGoing, no_answer: noAnswer } = meeting.counts;
  return (
    <li className='grid gap-x-6 gap-y-1.5 py-3 md:grid-cols-[15rem_minmax(0,1fr)_10rem]'>
      <div className='flex min-w-0 flex-col items-start'>
        <h3 className='max-w-full font-semibold wrap-anywhere'>
          <Link
            id={linkId}
            to='/admin/meetings/$meetingId'
            params={{ meetingId: meeting.id }}
            onClick={() => {
              onOpen(linkId);
            }}
            className={cn('block rounded-sm text-primary focus-ring hover:underline max-sm:py-2', isCancelled && 'line-through')}
          >
            {formatMeetingDay(meeting.starts_at, language, now)}
          </Link>
        </h3>
        <p className='tabular text-sm'>{formatMeetingTimes(meeting.starts_at, meeting.ends_at, language, now)}</p>
        {isCancelled ? <p className='text-sm font-semibold text-destructive'>{t('meetingView:cancelled')}</p> : null}
      </div>
      <div className='flex min-w-0 flex-col items-start gap-1'>
        <MeetingPlace meeting={meeting} />
        <ReferenceNames references={meeting.references} />
      </div>
      <p className='tabular flex flex-wrap gap-x-3 text-sm md:flex-col md:items-end'>
        <span>{t('counts.going', { count: going })}</span>
        <span className='text-muted-foreground'>{t('counts.notGoing', { count: notGoing })}</span>
        <span className='text-muted-foreground'>{t('counts.noAnswer', { count: noAnswer })}</span>
      </p>
    </li>
  );
}

function Section({ title, meetings, now, onOpen }: Readonly<ListProps & { title: string }>) {
  const titleId = useId();
  if (meetings.length === 0) return null;
  return (
    <section aria-labelledby={titleId} className='flex flex-col gap-2'>
      <h2 id={titleId} className='font-serif text-2xl font-semibold tracking-tight'>
        {title}
      </h2>
      <ul className='divide-y border-y'>
        {meetings.map((meeting) => (
          <Row key={meeting.id} meeting={meeting} now={now} onOpen={onOpen} />
        ))}
      </ul>
    </section>
  );
}

function NewMeetingButton() {
  const { t } = useTranslation('adminMeetings');
  return (
    <Button asChild className='max-sm:h-11'>
      <Link to='/admin/meetings/new'>{t('new')}</Link>
    </Button>
  );
}

function Sections({ meetings }: Readonly<{ meetings: readonly MeetingSummary[] }>) {
  const { t } = useTranslation('adminMeetings');
  const [openedAt] = useState(() => Date.now());
  const { keep } = useBeside();
  const remember = useReturnFocus(true);
  if (meetings.length === 0) {
    return (
      <EmptyState message={t('empty')}>
        <NewMeetingButton />
      </EmptyState>
    );
  }
  const { upcoming, past } = byWhen(meetings, openedAt);
  const onOpen = (linkId: string) => {
    remember(linkId);
    keep(<AdminMeetingsBeside />, '/admin/meetings/');
  };
  return (
    <>
      <Section title={t('upcoming')} meetings={upcoming} now={openedAt} onOpen={onOpen} />
      <Section title={t('past')} meetings={past} now={openedAt} onOpen={onOpen} />
    </>
  );
}

/** Every Meeting, to find one to run, and the way to plan the next. */
export function AdminMeetingsPage() {
  const { t } = useTranslation('adminMeetings');
  const meetings = useMeetings();
  return (
    <div className='flex w-full flex-col gap-8'>
      <div className='flex flex-wrap items-center justify-between gap-3'>
        <PageTitle>{t('title')}</PageTitle>
        {/* With no Meeting yet, the empty page offers it instead. */}
        {meetings.data?.length ? <NewMeetingButton /> : null}
      </div>
      <Loaded query={meetings}>{(found) => <Sections meetings={found} />}</Loaded>
    </div>
  );
}
