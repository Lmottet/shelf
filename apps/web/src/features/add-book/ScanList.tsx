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
import { useIsOnline } from '@/hooks/use-is-online';
import { cn } from '@/utils/cn';

import { AwaitedBook } from './AwaitedBook';
import { ByHand } from './ByHand';
import { useLookupFailure } from './lookup-failure';
import { useScanList } from './scan-list';
import { useScanPile, type PileEntry } from './scan-pile';

interface ChoiceProps {
  value: Ownership;
  disabled: boolean;
  onChange: (as: Ownership) => void;
  id?: string;
  'aria-label'?: string;
  /** An audiobook is neither lent nor borrowed. */
  isLendable?: boolean;
}

/** Owned, Wishlist or borrowed. */
function Choice({ onChange, isLendable = true, ...props }: Readonly<ChoiceProps>) {
  const { t } = useTranslation('addBook');
  return (
    <NativeSelect
      {...props}
      className='h-9'
      onChange={(event) => {
        onChange(event.target.value as Ownership);
      }}
    >
      {(isLendable ? (['owned', 'wishlist', 'borrowed'] as const) : (['owned', 'wishlist'] as const)).map((how) => (
        <NativeSelectOption key={how} value={how}>
          {t(`how.${how}`)}
        </NativeSelectOption>
      ))}
    </NativeSelect>
  );
}

/** The serif is for books' titles: an ISBN standing in for one is a number. */
function EntryTitle({ title, isIsbn }: Readonly<{ title: string; isIsbn: boolean }>) {
  return <h3 className={cn('max-w-full text-lg leading-snug font-semibold wrap-anywhere', isIsbn ? 'tabular' : 'font-serif')}>{title}</h3>;
}

/** One scanned book: what it is, or why it isn't known, and what becomes of it. */
function Entry({ entry, isRepeated }: Readonly<{ entry: PileEntry; isRepeated: boolean }>) {
  const { isbn, as, lookup, outcome, failure, isBusy, canPress } = entry;
  const { t } = useTranslation(['addBook', 'errors']);
  const failed = useLookupFailure();
  const { lookAgain } = lookup;
  let book;
  if (lookup.state === 'found') book = lookup.edition;
  else if (lookup.state === 'candidate') book = lookup.candidate;
  const title = book?.title ?? isbn;
  const authors = authorNames(book?.authors ?? []);

  const again = (onClick: () => void) => (
    <Button variant='outline' size='sm' disabled={isBusy} aria-label={t('scan.retryBook', { title })} onClick={onClick}>
      {t('retry')}
    </Button>
  );
  const choose = (
    <Choice aria-label={t('scan.asBook', { title })} value={as} disabled={isBusy} isLendable={book?.format !== 'audio'} onChange={entry.choose} />
  );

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
          <Button variant='outline' size='sm' disabled={isBusy || !canPress} aria-label={t('scan.confirmBook', { title })} onClick={entry.confirm}>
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
        {outcome ? <p className='text-sm text-muted-foreground'>{t(`scan.will.${outcome}`)}</p> : null}
        {failure ? <ErrorAlert>{t(errorMessageKey(failure))}</ErrorAlert> : null}
        {/* A book not saved yet is tried again by its own press. */}
        {failure && lookup.state === 'found' ? again(entry.addAgain) : null}
      </div>
      <Button
        variant='ghost'
        size='icon'
        className='size-11 shrink-0'
        disabled={isBusy}
        aria-label={t('scan.remove', { title })}
        onClick={entry.remove}
      >
        <X aria-hidden />
      </Button>
    </li>
  );
}

/** The books scanned and not yet added. Each is looked up as soon as it is here; one press adds those found. */
export function ScanList({ repeated }: Readonly<{ repeated?: string }>) {
  const { books } = useScanList();
  // Nothing to read while there is nothing scanned.
  return books.length > 0 ? <Scanned repeated={repeated} /> : null;
}

function Scanned({ repeated }: Readonly<{ repeated?: string }>) {
  const { t } = useTranslation('addBook');
  const choiceId = useId();
  const pile = useScanPile();
  const isOnline = useIsOnline();

  return (
    <section aria-labelledby='scanned' className='flex flex-col items-start gap-3'>
      <h2 id='scanned' className='font-serif text-2xl font-semibold'>
        {t('scan.list')}
      </h2>
      {pile.itemsFailure ? <LoadFailure error={pile.itemsFailure.error} onRetry={pile.itemsFailure.retry} /> : null}
      <div className='flex flex-col items-start gap-1.5'>
        <Label htmlFor={choiceId}>{t('scan.as')}</Label>
        <Choice id={choiceId} value={pile.choice} disabled={pile.isBusy} onChange={pile.choose} />
      </div>
      <ul className='flex w-full flex-col gap-2'>
        {pile.entries.map((entry) => (
          <Entry key={entry.isbn} entry={entry} isRepeated={entry.isbn === repeated} />
        ))}
      </ul>
      <div className='flex flex-wrap gap-2'>
        <Button disabled={!pile.canAddAll} onClick={pile.addAll}>
          {t('scan.addAll')}
        </Button>
        <ConfirmDialog
          trigger={
            <Button variant='ghost' disabled={pile.isBusy}>
              {t('scan.clear')}
            </Button>
          }
          title={t('scan.clearTitle')}
          description={t('scan.clearBody', { count: pile.entries.length })}
          cancel={t('scan.clearCancel')}
          confirm={t('scan.clearConfirm')}
          onConfirm={pile.clear}
        />
      </div>
      {!isOnline && pile.isBusy ? (
        <p role='status' className='text-sm'>
          {t('scan.addOffline')}
        </p>
      ) : null}
    </section>
  );
}
