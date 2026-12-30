import { useTranslation } from 'react-i18next';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useScannedLookup } from '@/domain/edition/queries';
import type { ScannedLookup } from '@/domain/edition/scanned-lookup';

import { AwaitedBook } from './AwaitedBook';
import { BookFacts } from './BookFacts';
import { CardHolders } from './CardHolders';
import { useLookupFailure } from './lookup-failure';
import { TryAgain } from './TryAgain';

/** The book a scan found, or what there is to say instead. */
function Book({ isbn, lookup }: Readonly<{ isbn: string; lookup: ScannedLookup }>) {
  const { t } = useTranslation('addBook');
  const failed = useLookupFailure();
  if (lookup.state === 'waiting') return <AwaitedBook />;
  if (lookup.state === 'failed') return <ErrorAlert>{failed(lookup.error)}</ErrorAlert>;
  if (lookup.state === 'not_found' || lookup.state === 'unavailable') {
    return <p role='status'>{t(lookup.state === 'not_found' ? 'notFound' : 'unavailable')}</p>;
  }
  if (lookup.state === 'found') {
    return (
      <BookFacts book={lookup.edition} seed={lookup.edition.id} isCompact>
        <CardHolders editionId={lookup.edition.id} />
      </BookFacts>
    );
  }
  return (
    <BookFacts book={lookup.candidate} seed={isbn} isCompact>
      <p role='status' className='text-sm'>
        {t('scan.candidate')}
      </p>
    </BookFacts>
  );
}

interface ScanCardProps {
  isbn: string;
  /** It was in the scan list already. */
  isRepeat: boolean;
  onScanMore: () => void;
  onDone: () => void;
}

/** What was scanned. Neither button waits for the lookup: the scan list goes on with it. */
export function ScanCard({ isbn, isRepeat, onScanMore, onDone }: Readonly<ScanCardProps>) {
  const { t } = useTranslation('addBook');
  const lookup = useScannedLookup(isbn);

  return (
    <div className='flex grow flex-col items-center gap-5'>
      <Book isbn={isbn} lookup={lookup} />
      {lookup.state === 'failed' || lookup.state === 'unavailable' ? <TryAgain onClick={lookup.lookAgain} /> : null}
      {isRepeat ? (
        <p role='status' className='text-sm font-medium'>
          {t('scan.repeat')}
        </p>
      ) : null}
      {/* At the foot of the screen, however short or long the card: a press doesn't move as the book arrives. The offsets are the dialog's padding. */}
      <div className='sticky -bottom-4 mt-auto -mb-4 flex w-full justify-center bg-background pt-2 pb-4'>
        <div className='flex w-full max-w-sm flex-col gap-2'>
          <Button className='h-11' onClick={onScanMore}>
            {t('scan.more')}
          </Button>
          <Button variant='outline' className='h-11' onClick={onDone}>
            {t('scan.done')}
          </Button>
        </div>
      </div>
    </div>
  );
}
