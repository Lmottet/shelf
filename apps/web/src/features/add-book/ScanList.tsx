import { useId } from 'react';

import { X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Ownership } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Button } from '@/components/ui/button';
import { Cover } from '@/components/ui/cover';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { authorNames } from '@/domain/edition/author-names';
import { useScannedLookups } from '@/domain/edition/queries';
import type { ScannedLookup } from '@/domain/edition/scanned-lookup';
import { useOwnItems } from '@/domain/library-item/queries';
import { pressFor } from '@/features/library-item/use-take-book';
import { cn } from '@/utils/cn';
import { useIsOnline } from '@/utils/use-is-online';

import { AwaitedBook } from './AwaitedBook';
import { ByHand } from './ByHand';
import { useLookupFailure } from './lookup-failure';
import { useScanList } from './scan-list';
import { useAddScanned, type ReadyBook } from './use-add-scanned';

/** What the press will do with a book you have this way, or don't have. */
function outcomeKey(held: Ownership | undefined, chosen: Ownership) {
  const will = pressFor(held, chosen);
  if (will === 'add') return `add.${chosen}` as const;
  if (will === 'own') return held === 'borrowed' ? 'own.borrowed' : 'own.wishlist';
  if (will === 'borrow') return 'borrow';
  if (held === chosen) return `same.${chosen}` as const;
  return held === 'borrowed' ? 'stays.borrowed' : 'stays.owned';
}

interface ChoiceProps {
  value: Ownership;
  disabled: boolean;
  onChange: (as: Ownership) => void;
  id?: string;
  'aria-label'?: string;
}

/** Owned, Wishlist or borrowed. */
function Choice({ onChange, ...props }: Readonly<ChoiceProps>) {
  const { t } = useTranslation('addBook');
  return (
    <NativeSelect
      {...props}
      className='h-9 max-sm:h-11'
      onChange={(event) => {
        onChange(event.target.value as Ownership);
      }}
    >
      {(['owned', 'wishlist', 'borrowed'] as const).map((how) => (
        <NativeSelectOption key={how} value={how}>
          {t(`how.${how}`)}
        </NativeSelectOption>
      ))}
    </NativeSelect>
  );
}

interface EntryProps {
  isbn: string;
  lookup: ScannedLookup;
  /** What the press will do, once your books are read. */
  will?: ReturnType<typeof outcomeKey>;
  /** How this book is chosen. */
  chosen: Ownership;
  onChoose: (as: Ownership) => void;
  /** Why the press could not add it. */
  failure: unknown;
  isRepeated: boolean;
  isBusy: boolean;
  onRetry: () => void;
  /** Confirms a book only Google Books knows, and adds it. */
  onConfirm: () => void;
  /** Whether the press can be made: your books are read. */
  canPress: boolean;
  onRemove: () => void;
}

/** The serif is for books' titles: an ISBN standing in for one is a number. */
function EntryTitle({ title, isIsbn }: Readonly<{ title: string; isIsbn: boolean }>) {
  return <h3 className={cn('max-w-full text-lg leading-snug font-semibold wrap-anywhere', isIsbn ? 'tabular' : 'font-serif')}>{title}</h3>;
}

/** One scanned book: what it is, or why it isn't known, and what becomes of it. */
function Entry({ isbn, lookup, will, chosen, onChoose, failure, isRepeated, isBusy, onRetry, onConfirm, canPress, onRemove }: Readonly<EntryProps>) {
  const { t } = useTranslation(['addBook', 'errors']);
  const failed = useLookupFailure();
  const { lookAgain } = lookup;
  let book;
  if (lookup.state === 'found') book = lookup.edition;
  else if (lookup.state === 'candidate') book = lookup.candidate;
  const title = book?.title ?? isbn;
  const authors = authorNames(book?.authors ?? []);

  const again = (onClick: () => void) => (
    <Button variant='outline' size='sm' className='max-sm:h-11' disabled={isBusy} aria-label={t('scan.retryBook', { title })} onClick={onClick}>
      {t('retry')}
    </Button>
  );
  const choose = <Choice aria-label={t('scan.asBook', { title })} value={chosen} disabled={isBusy} onChange={onChoose} />;

  let state;
  switch (lookup.state) {
    case 'found': {
      state = choose;
      break;
    }
    case 'not_found': {
      state = (
        <>
          <p className='text-sm'>{t('notFound')}</p>
          <ByHand isbn={isbn} label='byHand' />
        </>
      );
      break;
    }
    case 'unavailable': {
      state = (
        <>
          <p className='text-sm'>{t('unavailable')}</p>
          {again(lookAgain)}
          {choose}
        </>
      );
      break;
    }
    case 'candidate': {
      state = (
        <>
          <p className='text-sm'>{t('scan.candidateEntry')}</p>
          {choose}
          <Button
            variant='outline'
            size='sm'
            className='max-sm:h-11'
            disabled={isBusy || !canPress}
            aria-label={t('scan.confirmBook', { title })}
            onClick={onConfirm}
          >
            {t('scan.confirm')}
          </Button>
          <ByHand isbn={isbn} label='notThis' />
        </>
      );
      break;
    }
    case 'failed': {
      state = (
        <>
          <ErrorAlert>{failed(lookup.error)}</ErrorAlert>
          {again(lookAgain)}
          {choose}
        </>
      );
      break;
    }
    case 'waiting': {
      state = (
        <>
          <AwaitedBook />
          {choose}
        </>
      );
    }
  }

  return (
    <li
      aria-current={isRepeated || undefined}
      className={cn('flex items-start gap-3 rounded-lg border p-3', isRepeated && 'border-primary ring-1 ring-primary')}
    >
      <Cover size='xs' title={title} author={authors} src={book?.cover_url} seed={lookup.state === 'found' ? lookup.edition.id : isbn} />
      <div className='flex min-w-0 flex-1 flex-col items-start gap-1'>
        <EntryTitle title={title} isIsbn={!book} />
        {authors ? <p className='max-w-full text-sm wrap-anywhere'>{authors}</p> : null}
        {state}
        {will ? <p className='text-sm text-muted-foreground'>{t(`scan.will.${will}`)}</p> : null}
        {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
        {/* A book not saved yet is tried again by its own press. */}
        {failure && lookup.state === 'found' ? again(onRetry) : null}
      </div>
      <Button variant='ghost' size='icon' className='size-11 shrink-0' disabled={isBusy} aria-label={t('scan.remove', { title })} onClick={onRemove}>
        <X aria-hidden />
      </Button>
    </li>
  );
}

/** The books scanned and not yet added. Each is looked up as soon as it is here; one press adds those found. */
export function ScanList({ repeated }: Readonly<{ repeated?: string }>) {
  const scans = useScanList();
  // Nothing to read while there is nothing scanned.
  return scans.books.length > 0 ? <Scanned {...scans} repeated={repeated} /> : null;
}

type ScannedProps = Pick<ReturnType<typeof useScanList>, 'books' | 'choice' | 'choose' | 'chooseFor' | 'remove' | 'clear'> & {
  repeated?: string;
};

function Scanned({ books, choice, choose, chooseFor, remove, clear, repeated }: Readonly<ScannedProps>) {
  const { t } = useTranslation('addBook');
  const choiceId = useId();
  // Your books first: a long list's lookups must not take their place under the API's limit.
  const items = useOwnItems();
  const lookups = useScannedLookups(books.map((book) => book.isbn));
  const { press, forget, isBusy, failures } = useAddScanned();
  const isOnline = useIsOnline();

  const ready: ReadyBook[] = books.flatMap(({ isbn, as }, index) => {
    const lookup = lookups[index];
    return lookup?.state === 'found' ? { isbn, edition: lookup.edition, as } : [];
  });

  return (
    <section aria-labelledby='scanned' className='flex flex-col items-start gap-3'>
      <h2 id='scanned' className='font-serif text-2xl font-semibold'>
        {t('scan.list')}
      </h2>
      {items.isLoadingError ? <LoadFailure error={items.error} onRetry={() => void items.refetch()} /> : null}
      <div className='flex flex-col items-start gap-1.5'>
        <Label htmlFor={choiceId}>{t('scan.as')}</Label>
        <Choice id={choiceId} value={choice} disabled={isBusy} onChange={choose} />
      </div>
      <ul className='flex w-full flex-col gap-2'>
        {books.map(({ isbn, as }, index) => {
          // One for each book, in their order.
          const lookup = lookups[index];
          if (!lookup) return null;
          const edition = lookup.state === 'found' ? lookup.edition : undefined;
          return (
            <Entry
              key={isbn}
              isbn={isbn}
              lookup={lookup}
              will={edition && items.data ? outcomeKey(items.data.find((item) => item.edition.id === edition.id)?.ownership, as) : undefined}
              chosen={as}
              onChoose={(next) => {
                chooseFor(isbn, next);
              }}
              failure={failures.get(isbn)}
              isRepeated={isbn === repeated}
              isBusy={isBusy}
              onRetry={() => {
                press(ready.filter((book) => book.isbn === isbn));
              }}
              onConfirm={() => {
                press([{ isbn, as }]);
              }}
              canPress={items.data !== undefined}
              onRemove={() => {
                forget(isbn);
                remove(isbn);
              }}
            />
          );
        })}
      </ul>
      <div className='flex flex-wrap gap-2'>
        <Button
          className='max-sm:h-11'
          disabled={isBusy || ready.length === 0 || !items.data}
          onClick={() => {
            // Oldest first, so that "just added" ends in the order of the list.
            press(ready.toReversed());
          }}
        >
          {t('scan.addAll')}
        </Button>
        <ConfirmDialog
          trigger={
            <Button variant='ghost' className='max-sm:h-11' disabled={isBusy}>
              {t('scan.clear')}
            </Button>
          }
          title={t('scan.clearTitle')}
          description={t('scan.clearBody', { count: books.length })}
          cancel={t('scan.clearCancel')}
          confirm={t('scan.clearConfirm')}
          onConfirm={() => {
            forget();
            clear();
          }}
        />
      </div>
      {isBusy && !isOnline ? (
        <p role='status' className='text-sm'>
          {t('scan.addOffline')}
        </p>
      ) : null}
    </section>
  );
}
