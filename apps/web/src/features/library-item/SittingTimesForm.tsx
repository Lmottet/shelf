import { useEffect, useId, useState, type ReactNode, type SubmitEvent } from 'react';

import { useTranslation } from 'react-i18next';

import type { SittingTimes } from '@shelf/contract/model';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { fromClubTime, toClubTime } from '@/utils/club-time';

interface SittingTimesFormProps {
  /** What the Sitting holds; empty for one being added. */
  startedAt?: string;
  endedAt?: string | null;
  isBusy: boolean;
  /** Only the times that were changed: the fields drop the seconds of the others. */
  onSave: (times: SittingTimes) => void;
  onCancel?: () => void;
  onDirty: (isDirty: boolean) => void;
  /** More to do with it, beside Save. */
  children?: ReactNode;
  /** More to give with the times, above them. */
  before?: ReactNode;
}

/** The start and the end of a Sitting, on the club's clock. */
export function SittingTimesForm({ startedAt, endedAt, isBusy, onSave, onCancel, onDirty, children, before }: Readonly<SittingTimesFormProps>) {
  const { t } = useTranslation('libraryItem');
  const id = useId();
  const held = { from: startedAt ? toClubTime(startedAt) : '', to: endedAt ? toClubTime(endedAt) : '' };
  const [typed, setTyped] = useState<{ from?: string; to?: string }>({});
  const [isMissing, setIsMissing] = useState(false);
  const from = typed.from ?? held.from;
  const to = typed.to ?? held.to;
  const isDirty = from !== held.from || to !== held.to;

  useEffect(() => {
    onDirty(isDirty);
    return () => {
      onDirty(false);
    };
  }, [isDirty, onDirty]);

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    setIsMissing(!from || !to);
    if (!from || !to) return;
    onSave({
      ...(from !== held.from && { started_at: fromClubTime(from) }),
      ...(to !== held.to && { ended_at: fromClubTime(to) }),
    });
  };

  const input = (name: 'from' | 'to', value: string) => (
    <div className='flex flex-col gap-1.5'>
      <Label htmlFor={`${id}-${name}`}>{t(`timer.${name}`)}</Label>
      <Input
        id={`${id}-${name}`}
        type='datetime-local'
        max={toClubTime(Date.now())}
        className='tabular h-9 max-sm:h-11'
        aria-invalid={isMissing && !value ? true : undefined}
        aria-describedby={isMissing && !value ? `${id}-${name}-error` : undefined}
        value={value}
        onChange={(event) => {
          setTyped({ ...typed, [name]: event.target.value });
        }}
      />
      {isMissing && !value ? (
        <p id={`${id}-${name}-error`} role='alert' className='text-sm text-destructive'>
          {t('timer.missing')}
        </p>
      ) : null}
    </div>
  );

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-2'>
      {before}
      <div className='flex flex-wrap items-end gap-3'>
        {input('from', from)}
        {input('to', to)}
        <div className='flex flex-wrap gap-1'>
          <Button type='submit' variant='outline' className='h-9 max-sm:h-11' disabled={isBusy}>
            {t('timer.save')}
          </Button>
          {onCancel ? (
            <Button type='button' variant='ghost' className='h-9 max-sm:h-11' disabled={isBusy} onClick={onCancel}>
              {t('timer.cancel')}
            </Button>
          ) : null}
          {children}
        </div>
      </div>
    </form>
  );
}
