import { useId, useState } from 'react';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { ListedTag } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Loaded } from '@/components/feedback/Loaded';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useCreateTag, useDeleteTag, useReadTags, useTags, useUpdateTag } from '@/domain/tag/queries';
import { useDialogSubject } from '@/hooks/use-dialog-subject';
import { useOpener } from '@/hooks/use-opener';

import { newTag, TagDialog, TagForm } from './TagDialog';

function Editor({ tag, onSaved }: Readonly<{ tag: ListedTag | null; onSaved: () => void }>) {
  const { t } = useTranslation('adminCatalogue');
  const create = useCreateTag();
  const update = useUpdateTag();
  const save = tag ? update : create;

  return (
    <TagForm
      initial={tag ? { name: tag.name, color: tag.color, is_spoiler: tag.is_spoiler, is_mood: tag.is_mood } : newTag()}
      submit={t(tag ? 'save' : 'tag.add')}
      taken='tag.taken'
      isPending={save.isPending}
      error={save.error}
      onSubmit={(values, changed) => {
        if (!tag) create.mutate(values, { onSuccess: onSaved });
        else if (Object.keys(changed).length === 0) onSaved();
        else update.mutate({ id: tag.id, changes: changed }, { onSuccess: onSaved });
      }}
    />
  );
}

interface RowProps {
  tag: ListedTag;
  deleteError: Error | null;
  onEdit: (opener: HTMLElement) => void;
  onDelete: (opener: HTMLElement) => Promise<void>;
}

function Row({ tag, deleteError, onEdit, onDelete }: Readonly<RowProps>) {
  const { t } = useTranslation(['adminCatalogue', 'errors']);
  const [isReading, setIsReading] = useState(false);
  const [readFailure, setReadFailure] = useState<Error | null>(null);
  const failure = readFailure ?? deleteError;

  return (
    <li className='flex flex-col gap-2 py-2'>
      <div className='flex items-center gap-3'>
        {/* The colour is the Tag's own, given by an Admin: data, not a token. */}
        <span aria-hidden className='size-3 shrink-0 rounded-full' style={{ backgroundColor: tag.color }} />
        <p className='flex min-w-0 flex-1 flex-wrap items-center gap-x-2 gap-y-1'>
          <span className='font-medium wrap-anywhere'>{tag.name}</span>
          {tag.is_spoiler ? <Badge variant='outline'>{t('tag.spoiler')}</Badge> : null}
        </p>
        <Button
          variant='ghost'
          size='sm'
          className='max-sm:h-11'
          aria-label={t('tag.editNamed', { name: tag.name })}
          onClick={(event) => {
            setReadFailure(null);
            onEdit(event.currentTarget);
          }}
        >
          {t('tag.edit')}
        </Button>
        <Button
          variant='ghost'
          size='sm'
          className='text-destructive max-sm:h-11'
          aria-label={t('tag.deleteNamed', { name: tag.name })}
          disabled={isReading}
          onClick={(event) => {
            setReadFailure(null);
            setIsReading(true);
            void onDelete(event.currentTarget)
              .catch((error: unknown) => {
                setReadFailure(error as Error);
              })
              .finally(() => {
                setIsReading(false);
              });
          }}
        >
          {t('tag.delete')}
        </Button>
      </div>
      {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
    </li>
  );
}

/** The Tags everyone picks from, Moods apart. */
export function TagsPage() {
  const { t } = useTranslation(['adminCatalogue', 'errors']);
  const id = useId();
  const tags = useTags();
  const readTags = useReadTags();
  const remove = useDeleteTag();
  // The Tag being written: a new one, or one that exists.
  const editor = useDialogSubject<ListedTag | null>();
  // What was read at the press: whether books have it is said from that.
  const doomed = useDialogSubject<ListedTag>();
  const { fallbackRef, remember, returnFocus, leaveRow } = useOpener<HTMLDivElement>();

  const askToDelete = async (tag: ListedTag, opener: HTMLElement) => {
    remember(opener);
    remove.reset();
    const all = await readTags();
    const current = all.find((one) => one.id === tag.id);
    // Gone already: the list just read no longer shows it.
    if (current) doomed.open(current);
  };

  const add = (label: string) => (
    <Button
      className='self-start max-sm:h-11'
      onClick={(event) => {
        remember(event.currentTarget);
        editor.open(null);
      }}
    >
      <Plus aria-hidden />
      {label}
    </Button>
  );

  const group = (key: 'tags' | 'moods', list: ListedTag[]) =>
    list.length > 0 ? (
      <section aria-labelledby={`${id}-${key}`} className='flex flex-col gap-2'>
        <h2 id={`${id}-${key}`} className='font-serif text-2xl font-semibold tracking-tight'>
          {t(`tag.${key}`)}
        </h2>
        <ul className='flex flex-col divide-y'>
          {list.map((tag) => (
            <Row
              key={tag.id}
              tag={tag}
              deleteError={remove.variables === tag.id ? remove.error : null}
              onEdit={(opener) => {
                remember(opener);
                editor.open(tag);
              }}
              onDelete={(opener) => askToDelete(tag, opener)}
            />
          ))}
        </ul>
      </section>
    ) : null;

  return (
    <div ref={fallbackRef} tabIndex={-1} className='flex w-full max-w-2xl min-w-0 flex-col gap-6 focus:outline-none'>
      <Loaded query={tags}>
        {(all) => {
          const byName = all.toSorted((a, b) => a.name.localeCompare(b.name));
          return all.length === 0 ? (
            <EmptyState message={t('tag.none')}>{add(t('tag.addFirst'))}</EmptyState>
          ) : (
            <>
              {add(t('tag.new'))}
              {group(
                'tags',
                byName.filter((tag) => !tag.is_mood),
              )}
              {group(
                'moods',
                byName.filter((tag) => tag.is_mood),
              )}
            </>
          );
        }}
      </Loaded>
      <TagDialog
        isOpen={editor.isOpen}
        title={t(editor.subject ? 'tag.editTitle' : 'tag.new')}
        onClose={() => {
          editor.close();
        }}
        returnFocus={returnFocus}
      >
        {editor.subject === undefined ? null : (
          <Editor
            key={editor.opening}
            tag={editor.subject}
            onSaved={() => {
              editor.close(editor.opening);
            }}
          />
        )}
      </TagDialog>
      <ConfirmDialog
        isOpen={doomed.isOpen}
        onOpenChange={(isOpen) => {
          if (!isOpen) doomed.close();
        }}
        title={t('tag.deleteTitle', { name: doomed.subject?.name })}
        description={t(doomed.subject?.in_use ? 'tag.deleteUsed' : 'tag.deleteUnused')}
        cancel={t('tag.keep')}
        confirm={t('tag.confirmDelete')}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          returnFocus();
        }}
        onConfirm={() => {
          if (doomed.subject) remove.mutate(doomed.subject.id, { onSuccess: leaveRow });
        }}
      />
    </div>
  );
}
