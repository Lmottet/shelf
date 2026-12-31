import { useState, type SubmitEvent } from 'react';

import { Plus } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';
import { LIMITS } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { useSaveNotes } from '@/domain/library-item/record';

import { bare, Failure, filled, FormButtons, Section, touch, useEditing } from './Parts';

function NotesForm({ item, onClose }: Readonly<{ item: OwnLibraryItem; onClose: () => void }>) {
  const { t } = useTranslation('book');
  const save = useSaveNotes(item.id);
  const [text, setText] = useState(item.notes ?? '');
  useDirty(text !== (item.notes ?? ''));
  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    save.mutate(text.trim() || null, { onSuccess: onClose });
  };
  return (
    <form onSubmit={submit} className='flex flex-col gap-2'>
      <Textarea
        aria-label={t('notes')}
        autoFocus
        maxLength={LIMITS.notes}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
        }}
      />
      <Failure error={save.error} />
      <FormButtons isBusy={save.isPending} onCancel={onClose} />
    </form>
  );
}

export function Notes({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation('book');
  const { editing, open, close, opener } = useEditing();
  const add = (
    <Button
      ref={opener('notes')}
      aria-label={item.notes ? undefined : t('addNotes')}
      variant='ghost'
      size='sm'
      className={item.notes ? `-mr-3 ${touch}` : bare}
      onClick={() => {
        open('notes');
      }}
    >
      {item.notes ? null : <Plus aria-hidden />}
      {t(item.notes ? 'correctNotes' : 'short.notes')}
    </Button>
  );
  if (!editing && !item.notes) return add;
  return (
    <Section title={t('notes')} className={filled} action={editing ? null : add}>
      {editing ? <NotesForm item={item} onClose={close} /> : null}
      {!editing && item.notes ? <p className='wrap-anywhere whitespace-pre-line'>{item.notes}</p> : null}
    </Section>
  );
}
