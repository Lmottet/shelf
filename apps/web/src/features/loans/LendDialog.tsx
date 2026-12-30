import { useCallback, useRef, useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem } from '@shelf/contract/model';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { Loaded } from '@/components/feedback/Loaded';
import { Button } from '@/components/ui/button';
import { Cover } from '@/components/ui/cover';
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { authorNames } from '@/domain/edition/author-names';
import { useOwnItems } from '@/domain/library-item/queries';
import { PersonLoanForm } from '@/features/library-item/PersonLoanForm';
import { useLanguage } from '@/libs/i18n';
import { hasWords } from '@/utils/match-words';

const authorsOf = (item: OwnLibraryItem) => authorNames(item.edition.authors);

/** Picks one of your owned books that is at home. */
function Picker({ books, onPick }: Readonly<{ books: readonly OwnLibraryItem[]; onPick: (item: OwnLibraryItem) => void }>) {
  const { t } = useTranslation('loans');
  const [typed, setTyped] = useState('');
  const shown = typed.trim() ? books.filter((item) => hasWords(typed, [item.edition.title, authorsOf(item)])) : books;
  return (
    <div className='flex min-h-0 flex-col gap-3'>
      <Input
        type='search'
        aria-label={t('findBook')}
        placeholder={t('findBook')}
        className='max-sm:h-11'
        value={typed}
        onChange={(event) => {
          setTyped(event.target.value);
        }}
      />
      {shown.length === 0 ? (
        <p role='status' className='py-4 text-sm text-muted-foreground'>
          {t('noBookMatches')}
        </p>
      ) : (
        <ul className='-mx-4 max-h-[min(20rem,45svh)] overflow-y-auto px-2 pb-3'>
          {shown.map((item) => (
            <li key={item.id}>
              <button
                type='button'
                className='flex w-full items-center gap-3 rounded-lg p-2 text-left focus-ring hover:bg-accent focus-visible:ring-inset'
                onClick={() => {
                  onPick(item);
                }}
              >
                <span aria-hidden>
                  <Cover size='xs' title={item.edition.title} src={item.edition.cover_url} seed={item.edition.id} />
                </span>
                <span className='flex min-w-0 flex-col'>
                  <span className='font-serif text-sm font-semibold wrap-anywhere'>{item.edition.title}</span>
                  <span className='text-xs wrap-anywhere text-muted-foreground'>{authorsOf(item)}</span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** For the steps with nothing else to leave by: the form has its own Cancel. */
function CloseButton() {
  const { t } = useTranslation('loans');
  return (
    <DialogClose asChild>
      <Button variant='ghost' size='sm' className='justify-self-end max-sm:h-11'>
        {t('close')}
      </Button>
    </DialogClose>
  );
}

/** What the dialog holds: a book to pick, then whom to and since when. */
function LendSteps({ onDone }: Readonly<{ onDone: () => void }>) {
  const { t } = useTranslation('loans');
  const language = useLanguage();
  const items = useOwnItems();
  const [pickedId, setPickedId] = useState<string | null>(null);
  const dirtyRef = useRef(false);
  const onDirty = useCallback((isDirty: boolean) => {
    dirtyRef.current = isDirty;
  }, []);

  const content = (held: NonNullable<typeof items.data>) => {
    const books = held
      .filter((item) => item.ownership === 'owned' && !item.lent)
      .toSorted((a, b) => a.edition.title.localeCompare(b.edition.title, language));
    const picked = books.find((item) => item.id === pickedId);

    if (!picked) {
      return (
        <>
          {books.length === 0 ? (
            <p>{t('noBook')}</p>
          ) : (
            <Picker
              books={books}
              onPick={(item) => {
                setPickedId(item.id);
              }}
            />
          )}
          <CloseButton />
        </>
      );
    }
    return (
      <div className='flex flex-col items-start gap-3'>
        <div className='flex items-center gap-3'>
          <span aria-hidden>
            <Cover size='sm' title={picked.edition.title} src={picked.edition.cover_url} seed={picked.edition.id} />
          </span>
          <div className='flex min-w-0 flex-col items-start'>
            <p className='font-serif font-semibold wrap-anywhere'>{picked.edition.title}</p>
            <Button
              variant='link'
              size='sm'
              className='px-0 max-sm:h-11'
              onClick={() => {
                setPickedId(null);
              }}
            >
              {t('otherBook')}
            </Button>
          </div>
        </div>
        <PersonLoanForm
          way='lend'
          editionId={picked.edition.id}
          itemId={picked.id}
          heading={t('whoTo')}
          cancel={t('cancel')}
          isFocused
          isPlain
          onDirty={onDirty}
          onSaved={onDone}
          onCancel={onDone}
        />
        <UnsavedChangesGuard unsaved={() => dirtyRef.current} />
      </div>
    );
  };

  return <Loaded query={items}>{content}</Loaded>;
}

export const lendButtonId = 'lend-book';

export function LendDialog({ isOpen, onClose }: Readonly<{ isOpen: boolean; onClose: () => void }>) {
  const { t } = useTranslation('loans');
  return (
    <Dialog
      open={isOpen}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        className='max-h-[calc(100svh-2rem)] grid-cols-[minmax(0,1fr)] overflow-y-auto'
        onCloseAutoFocus={(event) => {
          // The button that opened it may be the empty state's, gone once something is lent.
          event.preventDefault();
          document.querySelector<HTMLElement>(`#${lendButtonId}`)?.focus();
        }}
      >
        <DialogHeader>
          <DialogTitle>{t('lend')}</DialogTitle>
          <DialogDescription className='sr-only'>{t('lendDescription')}</DialogDescription>
        </DialogHeader>
        <LendSteps onDone={onClose} />
      </DialogContent>
    </Dialog>
  );
}
