import { useEffect, useRef, useState } from 'react';

import { getRouteApi, useNavigate } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Meeting } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { WithBeside } from '@/capabilities/navigation/beside/Beside';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { byWhen } from '@/domain/meeting/meeting';
import { useCancelMeeting, useCreateMeeting, useDeleteMeeting, useMeeting, useUpdateMeeting } from '@/domain/meeting/queries';
import { MeetingPlace } from '@/features/meeting-view/MeetingPlace';
import { useLanguage } from '@/libs/i18n';
import { formatInstantDay, formatMeetingDay, formatMeetingTimes } from '@/utils/format';

import { Answers } from './Answers';
import { MeetingForm } from './MeetingForm';
import { ReferenceNames } from './ReferenceNames';

/**
 * Leaves the page for what was done on it, without the unsaved form asking. A change can end after
 * the page was left: where the Admin went is where they stay.
 */
function useLeaving() {
  const leavingRef = useRef(false);
  const isOpenRef = useRef(true);
  useEffect(() => {
    isOpenRef.current = true;
    return () => {
      isOpenRef.current = false;
    };
  }, []);
  const leave = async (go: () => Promise<unknown>) => {
    if (!isOpenRef.current) return;
    leavingRef.current = true;
    await go();
  };
  return { isLeaving: () => leavingRef.current, leave };
}

/** The page of a new Meeting: saving it announces it, and shows its page. */
export function NewMeetingPage() {
  const { t } = useTranslation('adminMeetings');
  const navigate = useNavigate();
  const create = useCreateMeeting();
  const { isLeaving, leave } = useLeaving();
  return (
    <WithBeside>
      <div className='flex w-full max-w-2xl min-w-0 flex-col gap-6'>
        <PageTitle>{t('new')}</PageTitle>
        <MeetingForm
          isBusy={create.isPending || create.isSuccess}
          error={create.error}
          isLeaving={isLeaving}
          onSave={async ({ whole }) => {
            const meeting = await create.mutateAsync(whole);
            await leave(() => navigate({ to: '/admin/meetings/$meetingId', params: { meetingId: meeting.id }, replace: true }));
            return meeting;
          }}
        />
      </div>
    </WithBeside>
  );
}

/** What a cancelled Meeting said, which nothing changes now. */
function Facts({ meeting, now }: Readonly<{ meeting: Meeting; now: number }>) {
  const language = useLanguage();
  return (
    <div className='flex flex-col items-start gap-2'>
      <p className='tabular text-lg font-semibold'>{formatMeetingTimes(meeting.starts_at, meeting.ends_at, language, now)}</p>
      <MeetingPlace meeting={meeting} />
      <ReferenceNames references={meeting.references} />
      {meeting.description ? <p className='max-w-prose wrap-anywhere whitespace-pre-line'>{meeting.description}</p> : null}
    </div>
  );
}

function SavedMeeting({ meeting }: Readonly<{ meeting: Meeting }>) {
  const { t } = useTranslation(['adminMeetings', 'errors', 'meetingView']);
  const language = useLanguage();
  const navigate = useNavigate();
  const [openedAt] = useState(() => Date.now());
  const [wasOpen] = useState(!meeting.cancelled_at);
  const { isLeaving, leave } = useLeaving();
  const update = useUpdateMeeting(meeting.id);
  const cancel = useCancelMeeting(meeting.id);
  const remove = useDeleteMeeting(meeting.id, () => leave(() => navigate({ to: '/admin/meetings', replace: true })));

  const day = formatMeetingDay(meeting.starts_at, language, openedAt);
  // Mid-sentence, where the heading’s capital would be wrong in French.
  const namedDay = formatInstantDay(meeting.starts_at, language);
  const isCancelled = Boolean(meeting.cancelled_at);
  const isUpcoming = byWhen([meeting], openedAt).upcoming.length > 0;
  const hasStarted = Date.parse(meeting.starts_at) <= openedAt;
  const failure = cancel.error ?? remove.error;
  const isBusy = update.isPending || cancel.isPending || remove.isPending;

  return (
    <>
      <div className='flex flex-col items-start gap-1'>
        <PageTitle>{day}</PageTitle>
        {isCancelled ? <p className='font-semibold text-destructive'>{t('meetingView:cancelled')}</p> : null}
      </div>
      {isCancelled && wasOpen && !cancel.isSuccess ? <ErrorAlert>{t('errors:meeting_cancelled')}</ErrorAlert> : null}
      {isCancelled ? (
        <Facts meeting={meeting} now={openedAt} />
      ) : (
        <MeetingForm
          meeting={meeting}
          isBusy={isBusy}
          error={update.error}
          isLeaving={isLeaving}
          onSave={({ changes }) => update.mutateAsync(changes)}
        />
      )}
      <Answers meeting={meeting} />
      <div className='flex flex-col items-start gap-3 border-t pt-5'>
        {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
        <div className='flex flex-wrap gap-3'>
          {!isCancelled && isUpcoming ? (
            <ConfirmDialog
              trigger={
                <Button variant='outline' className='max-sm:h-11' disabled={isBusy}>
                  {t('cancel.action')}
                </Button>
              }
              title={t('cancel.title', { day: namedDay })}
              description={t(hasStarted ? 'cancel.warningStarted' : 'cancel.warning')}
              cancel={t('cancel.keep')}
              confirm={t('cancel.action')}
              onConfirm={() => {
                remove.reset();
                cancel.mutate();
              }}
            />
          ) : null}
          <ConfirmDialog
            trigger={
              <Button variant='outline' className='text-destructive max-sm:h-11' disabled={isBusy}>
                {t('delete.action')}
              </Button>
            }
            title={t('delete.title', { day: namedDay })}
            description={t(isCancelled || hasStarted ? 'delete.warning' : 'delete.warningUpcoming')}
            cancel={t('delete.keep')}
            confirm={t('delete.confirm')}
            onConfirm={() => {
              // Only a refusal is dropped: a success is what says this page did the cancelling.
              if (cancel.isError) cancel.reset();
              remove.mutate();
            }}
          />
        </div>
      </div>
    </>
  );
}

const route = getRouteApi('/_authenticated/_frame/admin/meetings/$meetingId');

function ReadMeeting({ meetingId }: Readonly<{ meetingId: string }>) {
  const meeting = useMeeting(meetingId);
  return <Loaded query={meeting}>{(found) => <SavedMeeting meeting={found} />}</Loaded>;
}

/** One Meeting: its form, the Answers, and calling it off or deleting it. */
export function MeetingPage() {
  const { meetingId } = route.useParams();
  return (
    <WithBeside>
      <div key={meetingId} className='flex w-full max-w-2xl min-w-0 flex-col gap-8'>
        <ReadMeeting meetingId={meetingId} />
      </div>
    </WithBeside>
  );
}
