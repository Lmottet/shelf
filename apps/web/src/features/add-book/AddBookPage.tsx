import { useEffect, useId, useRef, useState, type SubmitEvent } from 'react';

import { getRouteApi, Link } from '@tanstack/react-router';

import { ScanBarcode } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { normalizeIsbn } from '@shelf/shared';

import { useBarcodeReader } from '@/capabilities/barcode-reader/context';
import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useLookup } from '@/domain/edition/queries';
import { isLenderUnknown } from '@/features/library-item/use-take-book';

import { useAdded } from './Added';
import { completeIsbn, isWrongIsbn } from './isbn';
import { JustAdded } from './JustAdded';
import { LazyScanner } from './LazyScanner';
import { LoanForm } from './LoanForm';
import { LookupResult } from './LookupResult';
import { useScanList } from './scan-list';
import { ScanList } from './ScanList';

const route = getRouteApi('/_authenticated/_frame/library/add/');

/** Put a book in your Library from its ISBN, one after another. */
export function AddBookPage() {
  const { t } = useTranslation('addBook');
  const id = useId();
  const { isbn: asked, as: intent } = route.useSearch();
  const navigate = route.useNavigate();
  const { books, asking, ask, dirtyRef } = useAdded();
  const [typed, setTyped] = useState<string | null>(null);
  const [isEntered, setIsEntered] = useState(false);
  const [askedFor, setAskedFor] = useState<string | null>(null);
  /** The book to ask of next, once what is filled in for another may be dropped. */
  const [next, setNext] = useState<string | null>(null);
  const askOf = (itemId: string) => {
    setAskedFor(itemId);
    ask(itemId);
  };
  const fieldRef = useRef<HTMLInputElement>(null);
  const address = asked === undefined ? undefined : String(asked);
  const text = typed ?? address ?? '';
  const isbn = address === undefined ? undefined : (normalizeIsbn(address) ?? undefined);
  const isWrong = isWrongIsbn(text) || (isEntered && text !== '' && normalizeIsbn(text) === null);
  // An unknown ISBN has its own link, which carries it.
  const isUnknown = useLookup(isbn).state === 'not_found';
  const toAsk = books.find((book) => book.itemId === asking);
  const reader = useBarcodeReader();
  // Phones and tablets: a laptop's webcam is no barcode scanner.
  const [canScan] = useState(() => matchMedia('(pointer: coarse)').matches && reader.canOpen());
  const [isScanning, setIsScanning] = useState(false);
  const scans = useScanList();
  /** The book in the scan list that was scanned again. */
  const [repeated, setRepeated] = useState<string>();

  const didSaveScan = (next: string) => {
    const isNew = scans.keep(next);
    setRepeated(isNew ? undefined : next);
    return isNew;
  };

  // On arriving, ready for an ISBN; with one in the address, its book comes first.
  const [isFocusedOnArrival] = useState(asked === undefined);
  useEffect(() => {
    if (isFocusedOnArrival) fieldRef.current?.focus();
  }, [isFocusedOnArrival]);

  const look = (next: string | undefined) =>
    void navigate({ search: { as: intent, isbn: next === undefined ? undefined : Number(next) }, replace: true });

  const hint = `${id}-hint`;

  /** What the field now holds: a complete ISBN is looked up at once. */
  const enter = (text: string) => {
    setTyped(text);
    setIsEntered(false);
    const complete = completeIsbn(text);
    if (complete) {
      look(complete);
      // The next one typed or scanned replaces it.
      requestAnimationFrame(() => {
        if (fieldRef.current?.value === text) fieldRef.current.select();
      });
    } else if (asked !== undefined) look(undefined);
  };

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    setIsEntered(true);
    const next = normalizeIsbn(text);
    if (next) look(next);
  };

  /** The ISBN on screen now; none once the page is left. */
  const shownRef = useRef<string>(undefined);
  useEffect(() => {
    shownRef.current = isbn;
    return () => {
      shownRef.current = undefined;
    };
  }, [isbn]);

  // Added: empty and ready for the next one, unless that one is being typed already.
  const ready = (added: string) => {
    if (shownRef.current !== added) return;
    setTyped(null);
    setIsEntered(false);
    look(undefined);
    fieldRef.current?.focus();
  };

  return (
    <div className='mx-auto flex w-full max-w-3xl flex-col gap-10'>
      <UnsavedChangesGuard unsaved={() => dirtyRef.current} />
      <div className='flex flex-col gap-5'>
        <PageTitle>{t('title')}</PageTitle>
        <div className='flex flex-col items-start gap-1.5'>
          <form noValidate onSubmit={submit} className='flex w-full flex-col gap-1.5'>
            <Label htmlFor={id}>{t('isbn')}</Label>
            <div className='flex gap-2'>
              <Input
                ref={fieldRef}
                id={id}
                className='tabular h-11 min-w-0 text-base'
                autoComplete='off'
                inputMode='numeric'
                enterKeyHint='search'
                placeholder={t('isbnHint')}
                aria-invalid={isWrong || undefined}
                aria-describedby={isWrong ? `${id}-error ${hint}` : hint}
                value={text}
                onFocus={(event) => {
                  event.target.select();
                }}
                onChange={(event) => {
                  enter(event.target.value);
                }}
              />
              {/^\d{9}$/.test(text.replaceAll(/[\s-]/g, '')) ? (
                <Button
                  type='button'
                  variant='outline'
                  className='tabular h-11'
                  aria-label={t('endsInX')}
                  onClick={() => {
                    enter(`${text}X`);
                  }}
                >
                  X
                </Button>
              ) : null}
              {canScan ? (
                <Button
                  type='button'
                  variant='highlight'
                  className='h-11'
                  onClick={() => {
                    setIsScanning(true);
                  }}
                >
                  <ScanBarcode aria-hidden />
                  {t('scan.button')}
                </Button>
              ) : null}
            </div>
          </form>
          <p id={hint} className='text-sm text-muted-foreground'>
            {t('isbnWhere')}
          </p>
          {isWrong ? (
            <p id={`${id}-error`} role='alert' className='text-sm text-destructive'>
              {t('invalidIsbn')}
            </p>
          ) : null}
          {isUnknown ? null : (
            <Link
              to='/library/add/manual'
              search={{ as: intent }}
              className='rounded-sm py-2 text-sm font-medium text-primary underline underline-offset-4 focus-ring'
            >
              {t('noIsbn')}
            </Link>
          )}
        </div>
      </div>
      {isScanning ? (
        <LazyScanner
          onRead={didSaveScan}
          onClose={() => {
            setIsScanning(false);
          }}
        />
      ) : null}
      <ScanList repeated={repeated} />
      {isbn === undefined ? null : (
        <LookupResult
          key={isbn}
          isbn={isbn}
          onAdded={() => {
            ready(isbn);
          }}
        />
      )}
      <div className={books.length > 0 ? 'flex flex-col gap-4' : 'contents'}>
        <JustAdded
          onAsk={(itemId) => {
            if (dirtyRef.current) setNext(itemId);
            else askOf(itemId);
          }}
        />
        {toAsk && isLenderUnknown(toAsk.how, toAsk.loan) ? (
          <LoanForm key={toAsk.itemId} book={toAsk} isAskedFor={askedFor === toAsk.itemId} onClose={() => fieldRef.current?.focus()} />
        ) : null}
      </div>
      <ConfirmDialog
        isOpen={next !== null}
        onOpenChange={(isOpen) => {
          if (!isOpen) setNext(null);
        }}
        title={t('dropLender.title')}
        description={t('dropLender.description')}
        cancel={t('dropLender.cancel')}
        confirm={t('dropLender.confirm')}
        onConfirm={() => {
          dirtyRef.current = false;
          if (next) askOf(next);
        }}
      />
    </div>
  );
}
