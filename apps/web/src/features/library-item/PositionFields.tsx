import { useId, type FocusEvent } from 'react';

import { useTranslation } from 'react-i18next';

import type { ProgressUnit } from '@shelf/contract/model';

import { Input } from '@/components/ui/input';

import type { Typed } from './position';

const units = { page: 'progress.page', chapter: 'progress.chapter' } as const;

const selectAll = (event: FocusEvent<HTMLInputElement>) => {
  event.target.select();
};

interface PositionFieldsProps {
  unit: ProgressUnit;
  values: Typed;
  onChange: (values: Typed) => void;
  /** The id of what says why the values are refused. */
  errorId?: string;
}

/** Where you are: a page, a chapter, or the time left. */
export function PositionFields({ unit, values, onChange, errorId }: Readonly<PositionFieldsProps>) {
  const { t } = useTranslation('libraryItem');
  const id = useId();
  // A chapter's label is the longer one, and its number the shorter.
  const countWidth = unit === 'chapter' ? 'w-16 max-[22rem]:w-12 max-[22rem]:px-2 sm:w-20' : 'w-16 sm:w-20';

  /** `after`, where given, stands after the field in place of the label, which is then only announced. */
  const input = (name: keyof Typed, label: string, className: string, after?: string) => (
    <span className='flex items-center gap-1.5'>
      <label htmlFor={`${id}-${name}`} className={after ? 'sr-only' : 'text-xs text-muted-foreground'}>
        {label}
      </label>
      <Input
        id={`${id}-${name}`}
        inputMode='numeric'
        autoComplete='off'
        className={`tabular h-9 text-base max-sm:h-11 ${className}`}
        aria-invalid={errorId ? true : undefined}
        aria-describedby={errorId}
        value={values[name]}
        onFocus={selectAll}
        onChange={(event) => {
          onChange({ ...values, [name]: event.target.value.trim() });
        }}
      />
      {after ? (
        <span aria-hidden className='text-xs text-muted-foreground'>
          {after}
        </span>
      ) : null}
    </span>
  );

  return unit === 'remaining_minutes' ? (
    <fieldset className='flex flex-wrap items-center gap-2'>
      <legend className='sr-only'>{t('progress.timeLeft')}</legend>
      {/* Said on screen too: the time is what is left, not what was listened to. */}
      <span aria-hidden className='text-xs text-muted-foreground'>
        {t('progress.left')}
      </span>
      {input('hours', t('progress.hours'), 'w-12 sm:w-14', t('progress.hoursUnit'))}
      {input('count', t('progress.minutes'), 'w-12 sm:w-14', t('progress.minutesUnit'))}
    </fieldset>
  ) : (
    input('count', t(units[unit]), countWidth)
  );
}
