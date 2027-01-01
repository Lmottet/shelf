import { useState } from 'react';

import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Meeting, MeetingAnswer } from '@shelf/contract/model';

import { WithBeside } from '@/capabilities/navigation/beside/Beside';
import { useOpenFromList } from '@/capabilities/navigation/beside/use-open-from-list';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Button } from '@/components/ui/button';
import { authorNames } from '@/domain/edition/author-names';
import { useMeeting } from '@/domain/meeting/queries';
import { BookRow } from '@/features/library-item/BookRow';
import { OwnItemsFailure } from '@/features/library-item/OwnItemsFailure';
import { MeetingPlace } from '@/features/meeting-view/MeetingPlace';
import { YourAnswer } from '@/features/meeting-view/YourAnswer';
import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';
import { formatMeetingDay, formatMeetingTimes } from '@/utils/format';

import { MeetingBooksBeside } from './MeetingBooksBeside';

const route = getRouteApi('/_authenticated/_frame/meetings/$meetingId');

const sectionHeading = 'font-serif text-2xl font-semibold tracking-tight';

function Books({ meetingId, references }: Readonly<{ meetingId: string; references: Meeting['references'] }>) {
  const { t } = useTranslation('meetings');
  const open = useOpenFromList(true);
  if (references.length === 0) return null;
  return (
    <section className='flex flex-col gap-3'>
      <h2 className={sectionHeading}>{t('books')}</h2>
      <OwnItemsFailure />
      <ul aria-label={t('books')} className='divide-y border-y'>
        {references.map((reference) =>
          reference.kind === 'edition' ? (
            <BookRow
              key={reference.edition.id}
              headingAs='h3'
              edition={reference.edition}
              facts={[]}
              onOpen={(linkId) => {
                open(linkId, { entries: <MeetingBooksBeside meetingId={meetingId} />, under: '/books/' });
              }}
            >
              {reference.edition.authors.length > 0 ? (
                <p className='max-w-full text-sm wrap-anywhere'>{authorNames(reference.edition.authors)}</p>
              ) : null}
            </BookRow>
          ) : (
            <li key={reference.series.id} className='flex flex-col items-start gap-1 py-4'>
              <h3 className='max-w-full font-serif text-base leading-snug font-semibold wrap-anywhere sm:text-lg'>
                <Link
                  to='/series/$seriesId'
                  params={{ seriesId: reference.series.id }}
                  className='block rounded-sm touch-link focus-ring hover:underline'
                >
                  {reference.series.name}
                </Link>
              </h3>
              <p className='text-sm text-muted-foreground'>{t('series')}</p>
            </li>
          ),
        )}
      </ul>
    </section>
  );
}

function Names({ title, answers }: Readonly<{ title: string; answers: readonly MeetingAnswer[] }>) {
  const { t } = useTranslation(['meetings', 'meetingView']);
  return (
    <div className='flex flex-col gap-1'>
      <h3 className='text-base font-semibold'>
        {title} <span className='tabular font-normal text-muted-foreground'>{answers.length}</span>
      </h3>
      <ul aria-label={title} className='flex flex-col gap-0.5'>
        {answers.map((answer) => (
          <li key={answer.user.id} className='wrap-anywhere'>
            {answer.user.display_name ?? t('meetingView:unnamed')}
            {answer.set_by_admin ? <span className='text-sm text-muted-foreground'> {t('byOrganiser')}</span> : null}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Who is going and who is not, by name. Those who have not answered are only counted. */
function Attendance({ meeting }: Readonly<{ meeting: Meeting }>) {
  const { t } = useTranslation('meetings');
  const { going, not_going: notGoing, counts } = meeting;
  return (
    <section className='flex flex-col gap-3'>
      <h2 className={sectionHeading}>{t('who')}</h2>
      {going.length === 0 ? <p>{t('nobody')}</p> : null}
      <div className='grid gap-4 empty:hidden sm:grid-cols-2'>
        {going.length > 0 ? <Names title={t('going')} answers={going} /> : null}
        {notGoing.length > 0 ? <Names title={t('notGoing')} answers={notGoing} /> : null}
      </div>
      {counts.no_answer > 0 ? <p className='tabular text-sm text-muted-foreground'>{t('noAnswer', { count: counts.no_answer })}</p> : null}
    </section>
  );
}

function Details({ meeting, now }: Readonly<{ meeting: Meeting; now: number }>) {
  const { t } = useTranslation('meetingView');
  const language = useLanguage();
  const isCancelled = Boolean(meeting.cancelled_at);
  return (
    <>
      <div className='flex flex-col items-start gap-2'>
        <Link
          to='/clubs/$clubId'
          params={{ clubId: meeting.club.id }}
          className='rounded-sm touch-link text-sm font-medium wrap-anywhere text-primary focus-ring hover:underline'
        >
          {meeting.club.name}
        </Link>
        <div className={cn(isCancelled && 'line-through')}>
          <PageTitle>{formatMeetingDay(meeting.starts_at, language, now)}</PageTitle>
        </div>
        {isCancelled ? <p className='font-semibold text-destructive'>{t('cancelled')}</p> : null}
        <p className='tabular text-lg font-semibold'>{formatMeetingTimes(meeting.starts_at, meeting.ends_at, language, now)}</p>
        <MeetingPlace meeting={meeting} />
        {meeting.can_manage ? (
          <Button asChild variant='outline'>
            <Link to='/meetings/$meetingId/edit' params={{ meetingId: meeting.id }}>
              {t('edit')}
            </Link>
          </Button>
        ) : null}
        <YourAnswer meeting={meeting} className='mt-2' />
      </div>
      <Books meetingId={meeting.id} references={meeting.references} />
      {meeting.description ? <p className='max-w-prose wrap-anywhere whitespace-pre-line'>{meeting.description}</p> : null}
      <Attendance meeting={meeting} />
    </>
  );
}

/** One Meeting: when and where it is, what to read, and who is coming. */
export function MeetingPage() {
  const { t } = useTranslation('meetings');
  const language = useLanguage();
  const { meetingId } = route.useParams();
  const meeting = useMeeting(meetingId);
  const [openedAt] = useState(() => Date.now());
  useDocumentTitle(meeting.data ? formatMeetingDay(meeting.data.starts_at, language, openedAt) : t('meeting'));

  return (
    <WithBeside parent='meetings'>
      <div key={meetingId} className='flex w-full max-w-3xl min-w-0 flex-col gap-8'>
        <Loaded query={meeting} isOneThing>
          {(found) => <Details meeting={found} now={openedAt} />}
        </Loaded>
      </div>
    </WithBeside>
  );
}
