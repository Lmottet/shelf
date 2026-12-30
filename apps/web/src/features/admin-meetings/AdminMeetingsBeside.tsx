import { useTranslation } from 'react-i18next';

import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { MeetingsSideList } from '@/features/meeting-view/MeetingsSideList';

/** The Meetings as the list showed them, kept beside one of them. */
export function AdminMeetingsBeside() {
  const { t } = useTranslation(['adminMeetings', 'meetingView']);
  return (
    <MeetingsSideList
      upcomingTitle={t('upcoming')}
      pastTitle={t('past')}
      entry={(meeting, day) => (
        <BesideEntry
          key={meeting.id}
          to='/admin/meetings/$meetingId'
          params={{ meetingId: meeting.id }}
          replace
          plain
          heading={day}
          subtitle={meeting.place ?? undefined}
          note={meeting.cancelled_at ? t('meetingView:cancelled') : t('counts.going', { count: meeting.counts.going })}
        />
      )}
    />
  );
}
