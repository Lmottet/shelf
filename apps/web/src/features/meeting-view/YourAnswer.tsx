import { useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { MeetingSummary } from '@shelf/contract/model';
import { ApiError, errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useAnswerMeeting } from '@/domain/meeting/queries';
import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';
import { formatDateAndTime } from '@/utils/format';

/**
 * Going or not: saved at once until it starts, then only shown. A cancelled Meeting shows what
 * was answered. A refusal stays said after the Meeting has been read again, with or without the choice.
 */
export function YourAnswer({ meeting, className }: Readonly<{ meeting: MeetingSummary; className?: string }>) {
  const { t } = useTranslation(['meetingView', 'errors']);
  const language = useLanguage();
  const answer = useAnswerMeeting(meeting.id);
  const [openedAt] = useState(() => Date.now());
  const saved = meeting.my_answer ? meeting.my_answer === 'going' : null;
  const going = answer.isPending ? answer.variables : saved;
  // The server's clock decides: a refusal closes the choice even where this one is behind.
  const hasStarted = Date.parse(meeting.starts_at) <= openedAt || (answer.error instanceof ApiError && answer.error.code === 'meeting_started');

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

  const isCancelled = Boolean(meeting.cancelled_at);
  let shown = null;
  if (!isCancelled && !hasStarted) {
    shown = (
      <div role='group' aria-label={t('yourAnswer', { date: formatDateAndTime(meeting.starts_at, language) })} className='flex flex-wrap gap-2'>
        {choice(true, t('going'))}
        {choice(false, t('notGoing'))}
      </div>
    );
  } else if (saved !== null) {
    const said = saved ? 'youGo' : 'youSkip';
    const hadSaid = saved ? 'youWouldGo' : 'youWouldSkip';
    shown = <p className='text-sm'>{t(isCancelled ? hadSaid : said)}</p>;
  }

  if (!shown && !answer.error) return null;
  return (
    <div className={cn('flex flex-col items-start gap-1', className)}>
      {shown}
      {answer.error ? <ErrorAlert>{t(errorMessageKey(answer.error))}</ErrorAlert> : null}
    </div>
  );
}
