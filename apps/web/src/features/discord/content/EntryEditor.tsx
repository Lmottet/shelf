import { useEffect, useRef, type ReactNode } from 'react';

import { useMutation } from '@tanstack/react-query';
import { useNavigate, type LinkProps } from '@tanstack/react-router';

import type { FieldValues, Path, UseFormReturn } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { FieldMessagesContext } from '@/components/form/field-messages';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';
import { useShowChange, type Change, type Content } from '@/domain/discord-content/queries';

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
  const leavingRef = useRef(false);
  const isOpenRef = useRef(true);
  useEffect(() => {
    isOpenRef.current = true;
    return () => {
      isOpenRef.current = false;
    };
  }, []);
  const { isDirty } = form.formState;

  // To the list first: this page would not find a deleted entry in a list already without it.
  const done = (change: Change<Entry>) => {
    leavingRef.current = true;
    return show(change, async () => {
      // A save can end after the page was left: where they went is where they stay.
      if (isOpenRef.current) await navigate({ to: listTo });
    });
  };

  const saving = useMutation({
    meta: { modifies: [content.subject] },
    mutationFn: save,
    onSuccess: (saved) => done((entries) => [...entries.filter((entry) => entry.id !== saved.id), saved]),
    onError: (error) => {
      const refusal = refused?.(error);
      if (refusal) form.setError(refusal.field, { message: refusal.message }, { shouldFocus: true });
    },
  });
  const deleting = useMutation({
    meta: { modifies: [content.subject] },
    mutationFn: async () => removal?.remove(),
    onSuccess: () => done((entries) => entries.filter((entry) => entry.id !== removal?.id)),
  });

  // Only the last action tried has something to say.
  const submit = form.handleSubmit((values) => {
    deleting.reset();
    saving.mutate(values);
  });
  const saveFailure = saving.error && !refused?.(saving.error) ? saving.error : null;
  const failure = saveFailure ?? deleting.error;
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
              <Button type='submit' disabled={isBusy}>
                {t('content.save')}
              </Button>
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
                    saving.reset();
                    deleting.mutate();
                  }}
                />
              ) : null}
            </div>
          </form>
        </Form>
      </FieldMessagesContext>
      <UnsavedChangesGuard unsaved={() => isDirty && !leavingRef.current} />
    </section>
  );
}
