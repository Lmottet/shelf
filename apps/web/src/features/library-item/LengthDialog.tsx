import { useState } from 'react';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Edition, Format, LengthChange } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Field } from '@/components/form/Field';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '@/components/ui/dialog';
import { Form } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { useFillLength } from '@/domain/edition/queries';
import { lengthMaximums, MAX_HOURS, typedLength } from '@/domain/library-item/length';

/** What is counted for each Format; audio adds hours to its minutes. */
const labels = { physical: 'length.pages', ebook: 'length.chapters', audio: 'length.minutes' } as const;

const additions = { physical: 'length.addPages', ebook: 'length.addChapters', audio: 'length.addDuration' } as const;

interface Values {
  hours: string;
  count: string;
}

interface LengthFormProps {
  format: Format;
  error: string | null;
  isBusy: boolean;
  onSave: (length?: LengthChange) => void;
}

/** The form itself, mounted only while the dialog is open, so that each opening starts empty. */
function LengthForm({ format, error, isBusy, onSave }: Readonly<LengthFormProps>) {
  const { t } = useTranslation('libraryItem');
  const form = useForm<Values>({ defaultValues: { hours: '', count: '' } });
  const { isDirty } = form.formState;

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
    onSave(typedLength(format, Number(hours), Number(count)));
  });

  return (
    <FieldMessagesContext value='libraryItem'>
      <Form {...form}>
        <form noValidate className='flex flex-col gap-4' onSubmit={(event) => void submit(event)}>
          <UnsavedChangesGuard unsaved={() => isDirty} />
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
            <Button type='submit' disabled={isBusy}>
              {t('length.save')}
            </Button>
          </DialogFooter>
        </form>
      </Form>
    </FieldMessagesContext>
  );
}

/** Offered beside a Reading whose book has no Length, so that it never stands in the way of starting. */
export function AddLength({ edition, onSaved }: Readonly<{ edition: Edition; onSaved: () => void }>) {
  const { t } = useTranslation(['libraryItem', 'errors']);
  const [isOpen, setIsOpen] = useState(false);
  const fill = useFillLength(edition.id);

  return (
    <Dialog
      open={isOpen}
      onOpenChange={(open) => {
        if (!open && fill.isPending) return;
        if (!open) fill.reset();
        setIsOpen(open);
      }}
    >
      <DialogTrigger asChild>
        <Button variant='link' size='sm' className='h-auto px-0 py-1 max-sm:min-h-11'>
          {t(additions[edition.format])}
        </Button>
      </DialogTrigger>
      <DialogContent
        onCloseAutoFocus={(event) => {
          if (!fill.isSuccess) return;
          event.preventDefault();
          onSaved();
        }}
      >
        <DialogHeader>
          <DialogTitle>{t('length.title')}</DialogTitle>
          <DialogDescription>{t('length.description')}</DialogDescription>
        </DialogHeader>
        <LengthForm
          format={edition.format}
          error={fill.error ? t(errorMessageKey(fill.error)) : null}
          isBusy={fill.isPending}
          onSave={(length) => {
            if (length) {
              fill.mutate(length, {
                onSuccess: () => {
                  setIsOpen(false);
                },
              });
            } else setIsOpen(false);
          }}
        />
      </DialogContent>
    </Dialog>
  );
}
