import { useState } from 'react';

import { Link } from '@tanstack/react-router';

import { ArrowDown, CalendarDays } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Loaded } from '@/components/feedback/Loaded';
import { Button } from '@/components/ui/button';
import { useAnswerMeeting, useMeeting } from '@/domain/meeting/queries';
import { useLanguage } from '@/libs/i18n';
import { formatDateAndTime, formatList, formatShortDateAndTime } from '@/utils/format';

const headingId = (id: string) => `home-meeting-${id}`;
const bookLink = 'rounded-sm font-serif font-semibold wrap-anywhere text-primary focus-ring hover:underline max-sm:py-2';

/** The one line at the top that says when the next Meeting is, and leads down to it. */
export function MeetingPeek({ meeting }: Readonly<{ meeting: MeetingSummary }>) {
  const { t } = useTranslation('home');
  const language = useLanguage();
  let answer = t('meeting.answer');
  if (meeting.cancelled_at) answer = t('meeting.cancelled');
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

/** Going or not: saved at once until it starts, then only shown. */
function YourAnswer({ meeting }: Readonly<{ meeting: MeetingSummary }>) {
  const { t } = useTranslation(['home', 'errors']);
  const language = useLanguage();
  const answer = useAnswerMeeting(meeting.id);
  const [openedAt] = useState(() => Date.now());
  const saved = meeting.my_answer ? meeting.my_answer === 'going' : null;
  const going = answer.isPending ? answer.variables : saved;

  if (Date.parse(meeting.starts_at) <= openedAt) {
    if (saved === null) return null;
    return <p className='text-sm'>{t(saved ? 'meeting.youGo' : 'meeting.youSkip')}</p>;
  }

  const choice = (isYes: boolean, label: string) => (
    <Button
      variant={going === isYes ? 'default' : 'outline'}
      size='sm'
      className='max-sm:h-11'
      aria-pressed={going === isYes}
      onClick={() => {
        answer.mutate(isYes);
      }}
    >
      {label}
    </Button>
  );

  return (
    <div className='flex flex-col items-start gap-1'>
      <div
        role='group'
        aria-label={t('meeting.yourAnswer', { date: formatDateAndTime(meeting.starts_at, language) })}
        className='flex flex-wrap gap-2'
      >
        {choice(true, t('meeting.going'))}
        {choice(false, t('meeting.notGoing'))}
      </div>
      {answer.error ? <ErrorAlert>{t(errorMessageKey(answer.error))}</ErrorAlert> : null}
    </div>
  );
}

/** Who is going, by name: read apart, so that the date shows without waiting. */
function Going({ id }: Readonly<{ id: string }>) {
  const { t } = useTranslation('home');
  const language = useLanguage();
  const meeting = useMeeting(id);
  return (
    <Loaded query={meeting}>
      {({ going }) => (
        <p className='text-sm wrap-anywhere text-muted-foreground'>
          {going.length > 0
            ? t('meeting.who', {
                names: formatList(
                  going.map(({ user }) => user.display_name ?? t('meeting.unnamed')),
                  language,
                ),
              })
            : t('meeting.nobody')}
        </p>
      )}
    </Loaded>
  );
}

function Place({ meeting }: Readonly<{ meeting: MeetingSummary }>) {
  const { place, link } = meeting;
  return (
    <>
      {place ? <p className='text-sm wrap-anywhere'>{place}</p> : null}
      {link ? (
        <p className='text-sm'>
          <a href={link} target='_blank' rel='noreferrer' className='rounded-sm break-all text-primary focus-ring hover:underline max-sm:py-2'>
            {link}
          </a>
        </p>
      ) : null}
    </>
  );
}

/** One Meeting: when, where, what it is about, who is going and your Answer. */
export function MeetingCard({ meeting }: Readonly<{ meeting: MeetingSummary }>) {
  const { t } = useTranslation('home');
  const language = useLanguage();
  const isCancelled = Boolean(meeting.cancelled_at);
  return (
    <section className='flex flex-col gap-2 rounded-2xl border bg-card p-3.5 shadow-sm sm:p-5'>
      <h2 id={headingId(meeting.id)} tabIndex={-1} className='scroll-mt-20 font-serif text-xl font-semibold focus-ring'>
        <Link to='/meetings/$meetingId' params={{ meetingId: meeting.id }} className='rounded-sm focus-ring hover:underline'>
          {t('meeting.heading')}
        </Link>
      </h2>
      <p className='font-semibold'>
        <span className={isCancelled ? 'line-through' : undefined}>{formatDateAndTime(meeting.starts_at, language)}</span>
        {isCancelled ? <span className='ml-2 text-destructive'>{t('meeting.cancelled')}</span> : null}
      </p>
      <Place meeting={meeting} />
      {meeting.references.length > 0 ? (
        <ul aria-label={t('meeting.books')} className='flex flex-wrap gap-x-3 gap-y-1 text-sm'>
          {meeting.references.map((reference) =>
            reference.kind === 'edition' ? (
              <li key={reference.edition.id}>
                <Link to='/books/$editionId' params={{ editionId: reference.edition.id }} className={bookLink}>
                  {reference.edition.title}
                </Link>
              </li>
            ) : (
              <li key={reference.series.id}>
                <Link to='/series/$seriesId' params={{ seriesId: reference.series.id }} className={bookLink}>
                  {reference.series.name}
                </Link>
              </li>
            ),
          )}
        </ul>
      ) : null}
      {isCancelled ? null : (
        <>
          <Going id={meeting.id} />
          <YourAnswer meeting={meeting} />
        </>
      )}
    </section>
  );
}
