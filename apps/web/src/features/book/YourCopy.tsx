import { useTranslation } from 'react-i18next';

import type { Edition, OwnLibraryItem } from '@shelf/contract/model';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { useOwnItems } from '@/domain/library-item/queries';
import { isAtHome } from '@/domain/library-item/rules';
import { isLenderUnknown } from '@/domain/library-item/take';
import { AddButtons } from '@/features/library-item/AddButtons';
import { useHeard } from '@/features/library-item/heard';
import { useTakeBook } from '@/features/library-item/use-take-book';

import { LoanHistory, Ownership } from './Loans';
import { Notes } from './Notes';
import { Failure, Section } from './Parts';
import { Quotes } from './Quotes';
import { Readings } from './Readings';
import { Status } from './Status';
import { Tags } from './Tags';

interface Asking {
  isAsking: boolean;
  onAsk: (isAsking: boolean) => void;
}

function Copy({ item, isAsking, onAsk }: Readonly<{ item: OwnLibraryItem } & Asking>) {
  const { t } = useTranslation('libraryItem');
  const isHeard = useHeard();
  // Nothing to say of a book you own and have at home: lending it is in "Actions".
  const isHome = isAtHome(item);
  return (
    <div className='flex flex-col gap-5'>
      <div className='flex flex-col gap-3'>
        {item.reading_status === 'not_started' && isHeard(item.edition) ? <p className='text-sm'>{t('entry.heard')}</p> : null}
        <Status item={item} />
        {isHome ? null : <Ownership item={item} isAsking={isAsking} onAsk={onAsk} />}
      </div>
      <div className='flex flex-wrap items-center gap-x-2 gap-y-4 [&:not(:has(>button))>hr]:hidden'>
        <Tags item={item} />
        <Quotes item={item} />
        <Notes item={item} />
        <Readings item={item} />
        <LoanHistory item={item} />
        <hr className='order-1 basis-full' />
      </div>
    </div>
  );
}

/** Your copy, or the three ways to have one. */
export function YourCopy({ edition, isAsking, onAsk }: Readonly<{ edition: Edition } & Asking>) {
  const { t } = useTranslation('book');
  const items = useOwnItems();
  const take = useTakeBook((item, loan) => {
    // What follows a borrowed press: from whom, unless a member recorded it.
    onAsk(isLenderUnknown(item.ownership, loan));
  });
  const item = items.data?.find((held) => held.edition.id === edition.id);

  let content;
  if (!items.data) content = items.isError ? <LoadFailure error={items.error} onRetry={() => void items.refetch()} /> : <Loading />;
  else if (item) content = <Copy key={item.id} item={item} isAsking={isAsking} onAsk={onAsk} />;
  else {
    content = (
      <div className='flex flex-col items-start gap-3'>
        <AddButtons
          title={edition.title}
          isBusy={take.isBusy}
          format={edition.format}
          onPick={(how) => {
            take.add(edition, how);
          }}
        />
        <Failure error={take.error} />
      </div>
    );
  }

  return (
    <Section level={2} title={t('yourCopy')} isTitleHidden>
      {content}
    </Section>
  );
}
