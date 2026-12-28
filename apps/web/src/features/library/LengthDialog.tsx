import { useRef, useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { Format, LengthChange } from '@shelf/contract/model';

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

/** Asked before a Reading starts on a book of unknown Length, in the unit of its Format. It can be skipped. */
export function LengthDialog({
  format,
  onStart,
  onCancel,
}: Readonly<{ format: Format; onStart: (length?: LengthChange) => void; onCancel: () => void }>) {
  const { t } = useTranslation('library');
  const [count, setCount] = useState('');
  const [hours, setHours] = useState('');
  const first = useRef<HTMLInputElement>(null);

  const length = (): LengthChange | undefined => {
    if (format === 'audio') {
      const total = Number(hours) * 60 + Number(count);
      return total > 0 ? { duration_minutes: total } : undefined;
    }
    if (!Number(count)) return undefined;
    return format === 'ebook' ? { chapter_count: Number(count) } : { page_count: Number(count) };
  };

  const field = (id: string, label: string, value: string, set: (value: string) => void, max: number, ref?: typeof first) => (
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
          first.current?.focus();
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
            onStart(length());
          }}
        >
          <div className='flex gap-3'>
            {format === 'audio' ? field('length-hours', t('length.hours'), hours, setHours, 1666, first) : null}
            {format === 'audio'
              ? field('length-count', t('length.minutes'), count, setCount, 59)
              : field(
                  'length-count',
                  format === 'ebook' ? t('length.chapters') : t('length.pages'),
                  count,
                  setCount,
                  format === 'ebook' ? 10000 : 100000,
                  first,
                )}
          </div>
          <AlertDialogFooter>
            <AlertDialogCancel type='button'>{t('length.cancel')}</AlertDialogCancel>
            <Button
              type='button'
              variant='outline'
              onClick={() => {
                onStart();
              }}
            >
              {t('length.skip')}
            </Button>
            <Button type='submit'>{t('length.start')}</Button>
          </AlertDialogFooter>
        </form>
      </AlertDialogContent>
    </AlertDialog>
  );
}
