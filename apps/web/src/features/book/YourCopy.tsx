import { useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { Edition, OwnLibraryItem } from '@shelf/contract/model';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { useOwnItems } from '@/domain/library-item/queries';
import { AddButtons } from '@/features/library-item/AddButtons';
import { useTakeBook } from '@/features/library-item/use-take-book';

import { LoanHistory, Ownership } from './Loans';
import { Notes } from './Notes';
import { Failure, Section } from './Parts';
import { Quotes } from './Quotes';
import { Readings } from './Readings';
import { RemoveBook } from './RemoveBook';
import { Status } from './Status';
import { Tags } from './Tags';

function Copy({ item, isAsking, onAsk }: Readonly<{ item: OwnLibraryItem; isAsking: boolean; onAsk: (isAsking: boolean) => void }>) {
  return (
    <div className='flex flex-col gap-8'>
      <div className='flex flex-col gap-4'>
        <Status item={item} />
        <Ownership item={item} isAsking={isAsking} onAsk={onAsk} />
      </div>
      <Tags item={item} />
      <Quotes item={item} />
      <Notes item={item} />
      <Readings item={item} />
      <LoanHistory item={item} />
      <RemoveBook item={item} />
    </div>
  );
}

/** Your copy, or the three ways to have one. */
export function YourCopy({ edition }: Readonly<{ edition: Edition }>) {
  const { t } = useTranslation('book');
  const items = useOwnItems();
  const [isAsking, setIsAsking] = useState(false);
  const take = useTakeBook((item, lender) => {
    // What follows a borrowed press: from whom, unless a member recorded it.
    setIsAsking(item.ownership === 'borrowed' && !lender);
  });
  const item = items.data?.find((held) => held.edition.id === edition.id);

  let content;
  if (!items.data) content = items.isError ? <LoadFailure error={items.error} onRetry={() => void items.refetch()} /> : <Loading />;
  else if (item) content = <Copy key={item.id} item={item} isAsking={isAsking} onAsk={setIsAsking} />;
  else {
    content = (
      <div className='flex flex-col items-start gap-3'>
        <AddButtons
          title={edition.title}
          isBusy={take.isBusy}
          onPick={(how) => {
            take.add(edition, how);
          }}
        />
        <Failure error={take.error} />
      </div>
    );
  }

  return (
    <Section level={2} title={t('yourCopy')}>
      {content}
    </Section>
  );
}
