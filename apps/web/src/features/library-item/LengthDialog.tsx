import type { ComponentProps } from 'react';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Format, LengthChange } from '@shelf/contract/model';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { lengthMaximums, MAX_HOURS, typedLength } from '@/domain/library-item/length';

/** What is counted for each Format; audio adds hours to its minutes. */
const labels = { physical: 'length.pages', ebook: 'length.chapters', audio: 'length.minutes' } as const;

interface Values {
  hours: string;
  count: string;
}

interface LengthDialogProps {
  format: Format;
  error: string | null;
  isBusy: boolean;
  onStart: (length?: LengthChange) => void;
  onCloseAutoFocus: ComponentProps<typeof DialogContent>['onCloseAutoFocus'];
}

/** The form itself, mounted only while the dialog is open, so that each opening starts empty. */
function LengthForm({ format, error, isBusy, onStart }: Readonly<Omit<LengthDialogProps, 'onCloseAutoFocus'>>) {
  const { t } = useTranslation('libraryItem');
  const form = useForm<Values>({ defaultValues: { hours: '', count: '' } });

  const field = (name: keyof Values, label: string, max: number) => (
    <Field
      control={form.control}
      name={name}
      label={label}
      className='flex-1 content-start'
      messageValues={{ max }}
      rules={{
        validate: (typed) => (Number.isSafeInteger(Number(typed)) && Number(typed) >= 0 && Number(typed) <= max) || 'length.range',
      }}
    >
      {(input) => <Input type='number' inputMode='numeric' {...input} />}
    </Field>
  );

  const submit = form.handleSubmit(({ hours, count }) => {
    onStart(typedLength(format, Number(hours), Number(count)));
  });

  return (
    <FieldMessagesContext value='libraryItem'>
      <Form {...form}>
        <form noValidate className='flex flex-col gap-4' onSubmit={(event) => void submit(event)}>
          <div className='flex gap-3'>
            {format === 'audio' ? field('hours', t('length.hours'), MAX_HOURS) : null}
            {field('count', t(labels[format]), lengthMaximums[format])}
          </div>
          {error ? <ErrorAlert>{error}</ErrorAlert> : null}
          <DialogFooter>
            <DialogClose asChild>
              <Button type='button' variant='outline' disabled={isBusy}>
                {t('length.cancel')}
              </Button>
            </DialogClose>
            <Button
              type='button'
              variant='ghost'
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
          </DialogFooter>
        </form>
      </Form>
    </FieldMessagesContext>
  );
}

/** Asked before a Reading starts on a book of unknown Length, in the unit of its Format. It can be skipped. */
export function LengthDialog({ onCloseAutoFocus, ...props }: Readonly<LengthDialogProps>) {
  const { t } = useTranslation('libraryItem');
  return (
    <DialogContent onCloseAutoFocus={onCloseAutoFocus}>
      <DialogHeader>
        <DialogTitle>{t('length.title')}</DialogTitle>
        <DialogDescription>{t('length.description')}</DialogDescription>
      </DialogHeader>
      <LengthForm {...props} />
    </DialogContent>
  );
}
