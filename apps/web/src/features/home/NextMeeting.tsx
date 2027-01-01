import { useState } from 'react';

import { Link } from '@tanstack/react-router';

import { ArrowDown, CalendarDays } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';

import { Loaded } from '@/components/feedback/Loaded';
import { useMeeting } from '@/domain/meeting/queries';
import { MeetingBooks } from '@/features/meeting-view/MeetingBooks';
import { MeetingPlace } from '@/features/meeting-view/MeetingPlace';
import { YourAnswer } from '@/features/meeting-view/YourAnswer';
import { useLanguage } from '@/libs/i18n';
import { formatDateAndTime, formatList, formatShortDateAndTime } from '@/utils/format';

const headingId = (id: string) => `home-meeting-${id}`;

/** The one line at the top that says when the next Meeting is, and leads down to it. */
export function MeetingPeek({ meeting }: Readonly<{ meeting: MeetingSummary }>) {
  const { t } = useTranslation(['home', 'meetingView']);
  const language = useLanguage();
  const [openedAt] = useState(() => Date.now());
  let answer = t(Date.parse(meeting.starts_at) <= openedAt ? 'meeting.started' : 'meeting.answer');
  if (meeting.cancelled_at) answer = t('meetingView:cancelled');
  else if (meeting.my_answer) answer = t(meeting.my_answer === 'going' ? 'meeting.peekGoing' : 'meeting.peekNotGoing');

  return (
    <button
      type='button'
      className='flex min-h-11 w-full cursor-pointer items-center justify-between gap-3 rounded-lg bg-primary-soft px-3 py-2 text-left text-sm font-medium text-primary-soft-foreground focus-ring sm:w-auto'
      onClick={() => {
        // Focus brings it into view.
        document.querySelector<HTMLElement>(`#${headingId(meeting.id)}`)?.focus();
      }}
    >
      <span className='flex items-center gap-2'>
        <CalendarDays aria-hidden className='size-4 shrink-0' />
        <span>
          {/* A phone has no room for it: the icon and the block it leads to say which. */}
          <span className='max-sm:sr-only'>{t('meeting.heading')} · </span>
          {formatShortDateAndTime(meeting.starts_at, language)}
        </span>
      </span>{' '}
      <span className='flex shrink-0 items-center gap-1'>
        {answer}
        <ArrowDown aria-hidden className='size-4' />
      </span>
    </button>
  );
}

/** Who is going, by name: read apart, so that the date shows without waiting. */
function Going({ id }: Readonly<{ id: string }>) {
  const { t } = useTranslation(['home', 'meetingView']);
  const language = useLanguage();
  const meeting = useMeeting(id);
  return (
    <Loaded query={meeting}>
      {({ going }) => (
        <p className='text-sm wrap-anywhere text-muted-foreground'>
          {going.length > 0
            ? t('meeting.who', {
                names: formatList(
                  going.map(({ user }) => user.display_name ?? t('meetingView:unnamed')),
                  language,
                ),
              })
            : t('meeting.nobody')}
        </p>
      )}
    </Loaded>
  );
}

/** One Meeting: when, where, what it is about, who is going and your Answer. */
export function MeetingCard({ meeting }: Readonly<{ meeting: MeetingSummary }>) {
  const { t } = useTranslation(['home', 'meetingView']);
  const language = useLanguage();
  const isCancelled = Boolean(meeting.cancelled_at);
  return (
    <section className='flex flex-col gap-2 rounded-2xl border bg-card p-3.5 shadow-sm sm:p-5'>
      <h2 id={headingId(meeting.id)} tabIndex={-1} className='scroll-mt-20 font-serif text-2xl font-semibold tracking-tight focus-ring'>
        <Link to='/meetings/$meetingId' params={{ meetingId: meeting.id }} className='rounded-sm touch-link focus-ring hover:underline'>
          {t('meeting.heading')}
        </Link>
      </h2>
      <p className='font-semibold'>
        <span className={isCancelled ? 'line-through' : undefined}>{formatDateAndTime(meeting.starts_at, language)}</span>
        {isCancelled ? <span className='ml-2 text-destructive'>{t('meetingView:cancelled')}</span> : null}
      </p>
      <MeetingPlace meeting={meeting} />
      <MeetingBooks references={meeting.references} large />
      {isCancelled ? null : <Going id={meeting.id} />}
      <YourAnswer meeting={meeting} />
    </section>
  );
}
