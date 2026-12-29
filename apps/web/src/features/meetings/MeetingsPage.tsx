import { useId, useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { useReturnFocus } from '@/capabilities/navigation/beside/use-return-focus';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { byWhen } from '@/domain/meeting/meeting';
import { useMeetings } from '@/domain/meeting/queries';

import { MeetingCard } from './MeetingCard';
import { MeetingsBeside } from './MeetingsBeside';

interface ListProps {
  meetings: readonly MeetingSummary[];
  now: number;
  onOpen: (linkId: string) => void;
}

function Section({ title, meetings, now, onOpen }: Readonly<ListProps & { title: string }>) {
  const titleId = useId();
  return (
    <section aria-labelledby={titleId} className='flex flex-col gap-4'>
      <h2 id={titleId} className='font-serif text-2xl font-semibold tracking-tight'>
        {title}
      </h2>
      <ul className='flex flex-col gap-3'>
        {meetings.map((meeting) => (
          <MeetingCard key={meeting.id} meeting={meeting} now={now} onOpen={onOpen} />
        ))}
      </ul>
    </section>
  );
}

function Sections({ meetings }: Readonly<{ meetings: readonly MeetingSummary[] }>) {
  const { t } = useTranslation('meetings');
  const [openedAt] = useState(() => Date.now());
  const { keep } = useBeside();
  const remember = useReturnFocus(true);
  const { upcoming, past } = byWhen(meetings, openedAt);
  const onOpen = (linkId: string) => {
    remember(linkId);
    keep(<MeetingsBeside />, '/meetings/');
  };
  return (
    <>
      {upcoming.length > 0 ? <Section title={t('upcoming')} meetings={upcoming} now={openedAt} onOpen={onOpen} /> : <p>{t('nothingUpcoming')}</p>}
      {past.length > 0 ? <Section title={t('past')} meetings={past} now={openedAt} onOpen={onOpen} /> : null}
    </>
  );
}

/** When the book club meets, what it reads, and whether you are going. */
export function MeetingsPage() {
  const { t } = useTranslation('meetings');
  const meetings = useMeetings();
  return (
    <div className='flex w-full max-w-3xl flex-col gap-10'>
      <PageTitle>{t('title')}</PageTitle>
      <Loaded query={meetings}>{(found) => <Sections meetings={found} />}</Loaded>
    </div>
  );
}
