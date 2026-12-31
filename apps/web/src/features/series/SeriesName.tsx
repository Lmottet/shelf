import { useId, useRef, useState, type SubmitEvent } from 'react';

import { useTranslation } from 'react-i18next';

import { errorMessageKey, LIMITS } from '@shelf/shared';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { PageTitle } from '@/components/layout/PageTitle';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useRenameSeries } from '@/domain/series/queries';

function RenameForm({ id, name, onClose }: Readonly<{ id: string; name: string; onClose: () => void }>) {
  const { t } = useTranslation(['series', 'errors']);
  const fieldId = useId();
  const errorId = useId();
  const rename = useRenameSeries(id);
  const [typed, setTyped] = useState(name);
  const [isMissing, setIsMissing] = useState(false);
  // Read at the moment of leaving, after a save too.
  const isUnsavedRef = useRef(false);
  // The heading that named the page is gone while this is open.
  useDocumentTitle(name);

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const next = typed.trim();
    if (next === '') {
      setIsMissing(true);
    } else if (next === name) {
      onClose();
    } else {
      rename.mutate(next, {
        onSuccess: () => {
          isUnsavedRef.current = false;
          onClose();
        },
      });
    }
  };

  return (
    <form
      noValidate
      onSubmit={submit}
      onKeyDown={(event) => {
        if (event.key === 'Escape' && !rename.isPending) onClose();
      }}
      className='flex flex-col gap-1.5'
    >
      <UnsavedChangesGuard unsaved={() => isUnsavedRef.current} />
      <h1 className='sr-only'>{name}</h1>
      <Label htmlFor={fieldId}>{t('name')}</Label>
      <div className='flex flex-wrap gap-2'>
        <div className='flex min-w-0 basis-full flex-col gap-1.5 sm:grow sm:basis-0'>
          <Input
            id={fieldId}
            autoFocus
            autoComplete='off'
            maxLength={LIMITS.name}
            aria-invalid={isMissing}
            aria-describedby={isMissing ? errorId : undefined}
            className='max-sm:h-11'
            value={typed}
            onChange={(event) => {
              setTyped(event.target.value);
              setIsMissing(false);
              isUnsavedRef.current = event.target.value.trim() !== name;
            }}
          />
          {isMissing ? (
            <p id={errorId} role='alert' className='text-sm text-destructive'>
              {t('nameRequired')}
            </p>
          ) : null}
        </div>
        <Button type='submit' className='max-sm:h-11' disabled={rename.isPending}>
          {t('save')}
        </Button>
        <Button type='button' variant='ghost' className='max-sm:h-11' disabled={rename.isPending} onClick={onClose}>
          {t('cancel')}
        </Button>
      </div>
      {rename.error ? <ErrorAlert>{t(errorMessageKey(rename.error))}</ErrorAlert> : null}
    </form>
  );
}

/** The Series name, which anyone may change for everyone. */
export function SeriesName({ id, name }: Readonly<{ id: string; name: string }>) {
  const { t } = useTranslation('series');
  const [isRenaming, setIsRenaming] = useState(false);
  // The button is gone while the form is open: it takes focus back when it is there again.
  const wasRenamingRef = useRef(false);

  if (isRenaming) {
    return (
      <RenameForm
        id={id}
        name={name}
        onClose={() => {
          setIsRenaming(false);
        }}
      />
    );
  }
  return (
    <div className='flex flex-wrap items-center justify-between gap-x-4 gap-y-2'>
      <div className='min-w-0'>
        <PageTitle>{name}</PageTitle>
      </div>
      <Button
        ref={(node) => {
          if (!node || !wasRenamingRef.current) return;
          wasRenamingRef.current = false;
          node.focus();
        }}
        variant='ghost'
        size='sm'
        className='max-sm:h-11'
        onClick={() => {
          wasRenamingRef.current = true;
          setIsRenaming(true);
        }}
      >
        {t('rename')}
      </Button>
    </div>
  );
}
