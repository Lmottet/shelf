import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import type { Answer, Meeting } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { useSetMeetingAnswer } from '@/domain/meeting/queries';
import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';

interface Member {
  id: string;
  name: string;
  answer: Answer | null;
  isByAdmin: boolean;
}

const choices = [
  { answer: 'going', label: 'answers.going' },
  { answer: 'not_going', label: 'answers.notGoing' },
  { answer: null, label: 'answers.none' },
] as const;

function AnswerRow({ meetingId, member, isReadOnly }: Readonly<{ meetingId: string; member: Member; isReadOnly: boolean }>) {
  const { t } = useTranslation(['meetingEditor', 'errors']);
  const nameId = useId();
  const set = useSetMeetingAnswer(meetingId, member.id);
  const shown = set.isPending ? set.variables : member.answer;
  return (
    <li className='flex flex-col gap-1 py-2'>
      <div className='flex flex-wrap items-center justify-between gap-x-4 gap-y-1'>
        <p className='min-w-0 flex-1 basis-40 wrap-anywhere'>
          <span id={nameId}>{member.name}</span>
          {member.isByAdmin ? <span className='text-sm text-muted-foreground'> {t('answers.byAdmin')}</span> : null}
        </p>
        {isReadOnly ? (
          <p className='text-sm'>{t(choices.find((choice) => choice.answer === member.answer)?.label ?? 'answers.none')}</p>
        ) : (
          <div role='group' aria-labelledby={nameId} className='flex flex-wrap gap-0.5 rounded-lg bg-secondary p-0.5'>
            {choices.map(({ answer, label }) => (
              <button
                key={label}
                type='button'
                aria-pressed={shown === answer}
                className={cn(
                  'h-8 rounded-md px-3 text-sm font-medium focus-ring transition-colors duration-150 pointer-coarse:h-11',
                  shown === answer ? 'bg-card font-semibold text-primary shadow-xs ring-1 ring-primary ring-inset' : 'hover:bg-card/60',
                )}
                onClick={() => {
                  if (shown !== answer) set.mutate(answer);
                }}
              >
                {t(label)}
              </button>
            ))}
          </div>
        )}
      </div>
      {!isReadOnly && set.error ? <ErrorAlert>{t(errorMessageKey(set.error))}</ErrorAlert> : null}
    </li>
  );
}

/** Every member once, by name, so that a row stays where it is when its Answer changes. */
export function Answers({ meeting }: Readonly<{ meeting: Meeting }>) {
  const { t } = useTranslation(['meetingEditor', 'meetingView']);
  const language = useLanguage();
  const titleId = useId();
  const members = [
    ...meeting.going.map((one) => ({ ...one, answer: 'going' as const })),
    ...meeting.not_going.map((one) => ({ ...one, answer: 'not_going' as const })),
    ...(meeting.no_answer ?? []).map((one) => ({ ...one, answer: null })),
  ]
    .map(({ user, answer, set_by_admin: isByAdmin }) => ({ id: user.id, name: user.display_name ?? t('meetingView:unnamed'), answer, isByAdmin }))
    .toSorted((a, b) => a.name.localeCompare(b.name, language) || a.id.localeCompare(b.id));
  const { going, not_going: notGoing, no_answer: noAnswer } = meeting.counts;
  return (
    <section aria-labelledby={titleId} className='flex flex-col gap-3'>
      <div className='flex flex-col gap-1'>
        <h2 id={titleId} className='font-serif text-2xl font-semibold tracking-tight'>
          {t('answers.title')}
        </h2>
        <p className='tabular text-sm text-muted-foreground'>
          {[t('counts.going', { count: going }), t('counts.notGoing', { count: notGoing }), t('counts.noAnswer', { count: noAnswer })].join(' · ')}
        </p>
      </div>
      <ul className='flex flex-col divide-y border-y'>
        {members.map((member) => (
          <AnswerRow key={member.id} meetingId={meeting.id} member={member} isReadOnly={Boolean(meeting.cancelled_at)} />
        ))}
      </ul>
    </section>
  );
}
