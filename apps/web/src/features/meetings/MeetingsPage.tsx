import { useId, useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';

import { useOpenFromList } from '@/capabilities/navigation/beside/use-open-from-list';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { useClubs } from '@/domain/club/queries';
import { byWhen } from '@/domain/meeting/meeting';
import { useMeetings } from '@/domain/meeting/queries';

import { MeetingCard } from './MeetingCard';
import { MeetingsBeside } from './MeetingsBeside';
import { MyClubs } from './MyClubs';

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
  const open = useOpenFromList(true);
  const { upcoming, past } = byWhen(meetings, openedAt);
  const onOpen = (linkId: string) => {
    open(linkId, { entries: <MeetingsBeside />, under: '/meetings/' });
  };
  return (
    <>
      {upcoming.length > 0 ? <Section title={t('upcoming')} meetings={upcoming} now={openedAt} onOpen={onOpen} /> : <p>{t('nothingUpcoming')}</p>}
      {past.length > 0 ? <Section title={t('past')} meetings={past} now={openedAt} onOpen={onOpen} /> : null}
    </>
  );
}

/** When your book clubs meet, what they read, whether you are going; and the clubs. */
export function MeetingsPage() {
  const { t } = useTranslation('meetings');
  const meetings = useMeetings();
  // In no club, there is no Meeting to wait for: the clubs say what to do.
  const isInNone = useClubs().data?.length === 0;
  return (
    <div className='flex w-full flex-col gap-8'>
      <PageTitle>{t('title')}</PageTitle>
      <div className='grid items-start gap-10 lg:grid-cols-[minmax(0,1fr)_18rem]'>
        {isInNone ? null : (
          <div className='flex min-w-0 flex-col gap-10'>
            <Loaded query={meetings}>{(found) => <Sections meetings={found} />}</Loaded>
          </div>
        )}
        <MyClubs />
      </div>
    </div>
  );
}
