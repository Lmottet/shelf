import { useEffect, useRef, type ReactNode } from 'react';

import { useMutation, useQueryClient, type QueryKey } from '@tanstack/react-query';
import { useBlocker, useNavigate, type LinkProps } from '@tanstack/react-router';

import type { FieldValues, Path, UseFormReturn } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import { Form } from '@/components/ui/form';

interface EntryEditorProps<Values extends FieldValues, Entry extends { id: string }> {
  title: string;
  form: UseFormReturn<Values>;
  /** The fields. */
  children: ReactNode;
  /** The list this kind of entry belongs to: its cache and its page. */
  listKey: QueryKey;
  /** Applies a change to the entries in what the cache holds, when that is more than the entries. */
  changeHeld?: (held: unknown, change: (entries: Entry[]) => Entry[]) => unknown;
  listTo: NonNullable<LinkProps['to']>;
  save: (values: Values) => Promise<Entry>;
  /**
   * The field a refusal of the API belongs under, with its message's key; `undefined` to say it by
   * the button. Called while rendering: it only answers.
   */
  refused?: (error: Error) => { field: Path<Values>; message: string } | undefined;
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
  listKey,
  changeHeld = (held, change) => change(held as Entry[]),
  listTo,
  save,
  refused,
  removal,
}: Readonly<EntryEditorProps<Values, Entry>>) {
  const { t } = useTranslation(['discord', 'errors']);
  const queryClient = useQueryClient();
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
  const blocker = useBlocker({
    shouldBlockFn: () => isDirty && !leavingRef.current,
    enableBeforeUnload: () => isDirty && !leavingRef.current,
    withResolver: true,
  });

  // To the list first: this page would not find a deleted entry in a list already without it.
  const done = async (change: (entries: Entry[]) => Entry[]) => {
    leavingRef.current = true;
    await queryClient.cancelQueries({ queryKey: listKey });
    // A save can end after the page was left: where they went is where they stay.
    if (isOpenRef.current) await navigate({ to: listTo });
    queryClient.setQueryData(listKey, (held: unknown) => (held === undefined ? undefined : changeHeld(held, change)));
    // The API orders the list.
    void queryClient.invalidateQueries({ queryKey: listKey });
  };

  const saving = useMutation({
    mutationFn: save,
    onSuccess: (saved) => done((entries) => [...entries.filter((entry) => entry.id !== saved.id), saved]),
    onError: (error) => {
      const refusal = refused?.(error);
      if (refusal) form.setError(refusal.field, { message: refusal.message }, { shouldFocus: true });
    },
  });
  const deleting = useMutation({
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
      <Form {...form}>
        <form noValidate className='flex flex-col gap-4' onSubmit={(event) => void submit(event)}>
          {children}
          {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
          <div className='flex flex-wrap justify-between gap-3'>
            <Button type='submit' disabled={isBusy}>
              {t('content.save')}
            </Button>
            {removal ? (
              <AlertDialog>
                <AlertDialogTrigger asChild>
                  <Button type='button' variant='outline' disabled={isBusy}>
                    {t('delete')}
                  </Button>
                </AlertDialogTrigger>
                <AlertDialogContent>
                  <AlertDialogHeader>
                    <AlertDialogTitle className='wrap-break-word'>{removal.title}</AlertDialogTitle>
                    <AlertDialogDescription>{t('content.deleteWarning')}</AlertDialogDescription>
                  </AlertDialogHeader>
                  <AlertDialogFooter>
                    <AlertDialogCancel>{t('cancel')}</AlertDialogCancel>
                    <AlertDialogAction
                      variant='destructive'
                      onClick={() => {
                        saving.reset();
                        deleting.mutate();
                      }}
                    >
                      {t('deleteConfirm')}
                    </AlertDialogAction>
                  </AlertDialogFooter>
                </AlertDialogContent>
              </AlertDialog>
            ) : null}
          </div>
        </form>
      </Form>
      <AlertDialog open={blocker.status === 'blocked'}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t('content.leaveTitle')}</AlertDialogTitle>
            <AlertDialogDescription>{t('content.leaveWarning')}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel onClick={() => blocker.reset?.()}>{t('content.stay')}</AlertDialogCancel>
            <AlertDialogAction variant='destructive' onClick={() => blocker.proceed?.()}>
              {t('content.leave')}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </section>
  );
}
