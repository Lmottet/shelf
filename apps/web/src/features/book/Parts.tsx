import { useId, useRef, useState, type ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { today } from '@/domain/library-item/item';
import { cn } from '@/utils/cn';

export const field = 'h-9 max-sm:h-11';
export const touch = 'max-sm:h-11';
export const textLink = 'rounded-sm font-medium text-primary underline underline-offset-4 focus-ring';

/** A section with something in it takes a row of its own, under a rule. */
export const filled = 'basis-full border-t pt-4';
/** An empty one is only the button that fills it: they share a last row. */
export const bare = `relative -left-2.5 order-2 ${touch}`;

/** One part of the page under its own heading, with what can be added to it beside the heading. */
export function Section({
  title,
  action,
  children,
  level = 3,
  className,
  isTitleHidden = false,
}: Readonly<{ title: string; action?: ReactNode; children?: ReactNode; level?: 2 | 3; className?: string; isTitleHidden?: boolean }>) {
  const id = useId();
  const Heading = level === 2 ? 'h2' : 'h3';
  return (
    <section aria-labelledby={id} className={cn('flex flex-col gap-3', className)}>
      <div className={cn('flex flex-wrap items-center justify-between gap-x-4 gap-y-1', isTitleHidden && 'sr-only')}>
        <Heading id={id} className={cn('wrap-anywhere', level === 2 ? 'font-serif text-2xl font-semibold tracking-tight' : 'font-semibold')}>
          {title}
        </Heading>
        {action}
      </div>
      {children}
    </section>
  );
}

/** Why a save was refused, where the action was. */
export function Failure({ error }: Readonly<{ error: Error | null }>) {
  const { t } = useTranslation(['book', 'errors']);
  return error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null;
}

/** A button that asks before something recorded is lost for good. */
export function AskFirst({
  label,
  name,
  title,
  description,
  confirm,
  isBusy,
  onConfirm,
}: Readonly<{
  label: string;
  /** What the button is called when its label alone would not say which one. */
  name: string;
  title: string;
  description: string;
  confirm: string;
  isBusy: boolean;
  onConfirm: () => void;
}>) {
  const { t } = useTranslation('book');
  return (
    <ConfirmDialog
      trigger={
        <Button type='button' variant='ghost' size='sm' className={touch} disabled={isBusy} aria-label={name}>
          {label}
        </Button>
      }
      title={title}
      description={description}
      cancel={t('cancel')}
      confirm={confirm}
      onConfirm={onConfirm}
    />
  );
}

/** Save and Cancel, at the foot of a form. */
export function FormButtons({ isBusy, onCancel }: Readonly<{ isBusy: boolean; onCancel?: () => void }>) {
  const { t } = useTranslation('book');
  return (
    <div className='flex gap-1'>
      <Button type='submit' variant='outline' className={field} disabled={isBusy}>
        {t('save')}
      </Button>
      {onCancel ? (
        <Button type='button' variant='ghost' className={field} disabled={isBusy} onClick={onCancel}>
          {t('cancel')}
        </Button>
      ) : null}
    </div>
  );
}

/** A labelled day, never after today. */
export function DayField({ label, value, onChange }: Readonly<{ label: string; value: string; onChange: (day: string) => void }>) {
  const id = useId();
  return (
    <div className='flex flex-col gap-1.5'>
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        type='date'
        max={today()}
        className={`tabular ${field}`}
        value={value}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      />
    </div>
  );
}

/**
 * What is open of a list: one entry being corrected, a new one, or nothing. The button that opened it
 * is gone while its form is open: it takes focus back, through `opener`, when it is there again.
 */
export function useEditing() {
  const [editing, setEditing] = useState<string | null>(null);
  const backRef = useRef<string | null>(null);
  return {
    editing,
    open: (key: string) => {
      backRef.current = key;
      setEditing(key);
    },
    close: () => {
      setEditing(null);
    },
    opener: (key: string) => (node: HTMLElement | null) => {
      if (!node || editing !== null || backRef.current !== key) return;
      backRef.current = null;
      node.focus();
    },
  };
}
