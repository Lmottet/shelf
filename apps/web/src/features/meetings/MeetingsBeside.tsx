import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';

import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { MeetingsSideList } from '@/features/meeting-view/MeetingsSideList';

/** The Meetings as the list showed them, kept beside one of them. */
export function MeetingsBeside() {
  const { t } = useTranslation(['meetings', 'meetingView']);
  const note = (meeting: MeetingSummary) => {
    if (meeting.cancelled_at) return t('meetingView:cancelled');
    if (!meeting.my_answer) return null;
    return t(meeting.my_answer === 'going' ? 'youGo' : 'youSkip');
  };
  return (
    <MeetingsSideList
      upcomingTitle={t('upcoming')}
      pastTitle={t('past')}
      entry={(meeting, day) => (
        <BesideEntry
          key={meeting.id}
          to='/meetings/$meetingId'
          params={{ meetingId: meeting.id }}
          replace
          plain
          heading={day}
          subtitle={meeting.place ?? undefined}
          note={note(meeting)}
        />
      )}
    />
  );
}
