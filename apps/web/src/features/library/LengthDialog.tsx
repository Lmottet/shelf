import { useRef, useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { Format, LengthChange } from '@shelf/contract/model';

import { ErrorAlert } from '@/components/ErrorAlert';
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

import { lengthFields } from './items';

/** What is counted for each Format; audio adds hours to its minutes. */
const counts = {
  physical: { label: 'length.pages', max: 100_000 },
  ebook: { label: 'length.chapters', max: 10_000 },
  audio: { label: 'length.minutes', max: 59 },
} as const;

/** Asked before a Reading starts on a book of unknown Length, in the unit of its Format. It can be skipped. */
export function LengthDialog({
  format,
  error,
  isBusy,
  onStart,
  onCancel,
}: Readonly<{ format: Format; error: string | null; isBusy: boolean; onStart: (length?: LengthChange) => void; onCancel: () => void }>) {
  const { t } = useTranslation('library');
  const [count, setCount] = useState('');
  const [hours, setHours] = useState('');
  const firstRef = useRef<HTMLInputElement>(null);

  const lengthTyped = (): LengthChange | undefined => {
    const total = (format === 'audio' ? Number(hours) * 60 : 0) + Number(count);
    if (!(total > 0)) return undefined;
    const length: LengthChange = {};
    length[lengthFields[format]] = total;
    return length;
  };

  const field = (id: string, label: string, value: string, set: (value: string) => void, max: number, ref?: typeof firstRef) => (
    <div className='flex flex-1 flex-col gap-1.5'>
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        ref={ref}
        type='number'
        inputMode='numeric'
        min={0}
        max={max}
        value={value}
        onChange={(event) => {
          set(event.target.value);
        }}
      />
    </div>
  );

  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open) onCancel();
      }}
    >
      <AlertDialogContent
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          firstRef.current?.focus();
        }}
      >
        <AlertDialogHeader>
          <AlertDialogTitle>{t('length.title')}</AlertDialogTitle>
          <AlertDialogDescription>{t('length.description')}</AlertDialogDescription>
        </AlertDialogHeader>
        <form
          className='flex flex-col gap-4'
          onSubmit={(event) => {
            event.preventDefault();
            onStart(lengthTyped());
          }}
        >
          <div className='flex gap-3'>
            {/* 1665 h 59 is the last whole hour under the API's 100,000 minutes. */}
            {format === 'audio' ? field('length-hours', t('length.hours'), hours, setHours, 1665, firstRef) : null}
            {field('length-count', t(counts[format].label), count, setCount, counts[format].max, format === 'audio' ? undefined : firstRef)}
          </div>
          {error ? <ErrorAlert>{error}</ErrorAlert> : null}
          <AlertDialogFooter>
            <AlertDialogCancel type='button'>{t('length.cancel')}</AlertDialogCancel>
            <Button
              type='button'
              variant='outline'
              disabled={isBusy}
              onClick={() => {
                onStart();
              }}
            >
              {t('length.skip')}
            </Button>
            <Button type='submit' disabled={isBusy}>
              {t('length.start')}
            </Button>
          </AlertDialogFooter>
        </form>
      </AlertDialogContent>
    </AlertDialog>
  );
}
