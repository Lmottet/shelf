import { useState } from 'react';

import { useFormState } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Edition, Format, LengthChange } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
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
import { useFillLength } from '@/domain/edition/queries';

import { LengthFields, useLengthForm } from './LengthFields';

const additions = { physical: 'length.addPages', ebook: 'length.addChapters', audio: 'length.addDuration' } as const;

interface LengthFormProps {
  format: Format;
  error: string | null;
  isBusy: boolean;
  onSave: (length?: LengthChange) => void;
}

/** The form itself, mounted only while the dialog is open, so that each opening starts empty. */
function LengthForm({ format, error, isBusy, onSave }: Readonly<LengthFormProps>) {
  const { t } = useTranslation('libraryItem');
  const { form, submit } = useLengthForm(format, onSave);
  const { isDirty } = useFormState({ control: form.control });

  return (
    <FieldMessagesContext value='libraryItem'>
      <Form {...form}>
        <form noValidate className='flex flex-col gap-4' onSubmit={(event) => void submit(event)}>
          <UnsavedChangesGuard unsaved={() => isDirty} />
          <div className='flex gap-3'>
            <LengthFields format={format} form={form} />
          </div>
          {error ? <ErrorAlert>{error}</ErrorAlert> : null}
          <DialogFooter>
            <DialogClose asChild>
              <Button type='button' variant='outline' disabled={isBusy}>
                {t('cancel')}
              </Button>
            </DialogClose>
            <Button type='submit' disabled={isBusy}>
              {t('save')}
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
