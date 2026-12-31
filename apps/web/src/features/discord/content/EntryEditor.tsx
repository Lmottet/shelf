import type { ReactNode } from 'react';

import { Link, useNavigate, type LinkProps } from '@tanstack/react-router';

import { useFormState } from 'react-hook-form';
import type { FieldValues, Path, UseFormReturn } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { useLeaving } from '@/capabilities/unsaved-changes/use-leaving';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { latestPress } from '@/components/feedback/latest-press';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { useRefusal } from '@/components/form/use-refusal';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { useContentChange, useShowChange, type Change, type Content } from '@/domain/discord-content/queries';

import type { MessageKey } from './message-key';

interface EntryEditorProps<Values extends FieldValues, Entry extends { id: string }> {
  title: string;
  form: UseFormReturn<Values>;
  /** The fields. */
  children: ReactNode;
  /** The kind of entry this is. */
  content: Content<Entry>;
  /** The page of its list. */
  listTo: NonNullable<LinkProps['to']>;
  save: (values: Values) => Promise<Entry>;
  /**
   * The field a refusal of the API belongs under, with its message's key; `undefined` to say it by
   * the button. Called while rendering: it only answers.
   */
  refused?: (error: Error) => { field: Path<Values>; message: MessageKey } | undefined;
  /** Absent while the entry does not exist yet. */
  removal?: {
    remove: () => Promise<unknown>;
    id: string;
    /** Names what goes. */
    title: string;
  };
}

/**
 * The create and edit page of one kind of content: Save, a confirmed deletion, and a question before
 * leaving with changes that are not saved. Both lead back to the list.
 */
export function EntryEditor<Values extends FieldValues, Entry extends { id: string }>({
  title,
  form,
  children,
  content,
  listTo,
  save,
  refused,
  removal,
}: Readonly<EntryEditorProps<Values, Entry>>) {
  const { t } = useTranslation(['discord', 'errors']);
  const show = useShowChange(content);
  const navigate = useNavigate();
  const { isLeaving, leave } = useLeaving();
  const { isDirty } = useFormState({ control: form.control });

  // To the list first: this page would not find a deleted entry in a list already without it.
  const done = (change: Change<Entry>) =>
    // A save can end after the page was left: where they went is where they stay.
    show(change, () => leave(() => navigate({ to: listTo })));

  const saving = useContentChange(content, save, {
    onSuccess: (saved) => done((entries) => [...entries.filter((entry) => entry.id !== saved.id), saved]),
  });
  // A refusal of a field is said under it.
  const unplaced = useRefusal(form, saving.error, (error) => refused?.(error));
  const deleting = useContentChange(content, async (_: null) => removal?.remove(), {
    onSuccess: () => done((entries) => entries.filter((entry) => entry.id !== removal?.id)),
  });

  const submit = form.handleSubmit((values) => {
    saving.mutate(values);
  });
  const { error } = latestPress(saving, deleting);
  const failure = error === saving.error ? unplaced : error;
  const isBusy = saving.isPending || deleting.isPending;

  return (
    <section className='flex flex-col gap-4'>
      <h2 className='font-serif text-2xl font-semibold'>{title}</h2>
      <FieldMessagesContext value='discord'>
        <Form {...form}>
          <form noValidate className='flex flex-col gap-4' onSubmit={(event) => void submit(event)}>
            {children}
            {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
            <div className='flex flex-wrap justify-between gap-3'>
              <div className='flex flex-wrap gap-2'>
                <Button type='submit' disabled={isBusy}>
                  {t('save')}
                </Button>
                {/* Asks first, like any way out, when something is not saved. */}
                <Button asChild variant='ghost'>
                  <Link to={listTo}>{t('cancel')}</Link>
                </Button>
              </div>
              {removal ? (
                <ConfirmDialog
                  trigger={
                    <Button type='button' variant='outline' disabled={isBusy}>
                      {t('delete')}
                    </Button>
                  }
                  title={removal.title}
                  description={t('content.deleteWarning')}
                  cancel={t('cancel')}
                  confirm={t('deleteConfirm')}
                  onConfirm={() => {
                    deleting.mutate(null);
                  }}
                />
              ) : null}
            </div>
          </form>
        </Form>
      </FieldMessagesContext>
      <UnsavedChangesGuard unsaved={() => isDirty && !isLeaving()} />
    </section>
  );
}
