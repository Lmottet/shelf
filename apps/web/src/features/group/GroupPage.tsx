import { useTranslation } from 'react-i18next';

import { AddressInput } from '@/components/base/AddressInput';
import { Loading } from '@/components/feedback/Loading';
import { PageTitle } from '@/components/layout/PageTitle';
import { useOwnedSearch } from '@/domain/edition/queries';
import { useDebounced } from '@/utils/use-debounced';

import { Found } from './Found';
import { Members } from './Members';
import { ReadingNow } from './ReadingNow';

/** Who has a book, what the others are reading, and the way to their Libraries. */
export function GroupPage({ q, onSearch }: Readonly<{ q: string | undefined; onSearch: (q: string | undefined) => void }>) {
  const { t } = useTranslation('group');
  const text = q?.trim() ?? '';
  const asked = useDebounced(text);
  const search = useOwnedSearch(asked);
  const found = asked ? (
    <Found
      text={asked}
      onClear={() => {
        onSearch(undefined);
      }}
    />
  ) : (
    <Loading />
  );

  return (
    <div className='flex flex-col gap-6'>
      <PageTitle>{t('title')}</PageTitle>
      <AddressInput
        type='search'
        aria-label={t('search')}
        placeholder={t('searchHint')}
        value={q ?? ''}
        onChange={(value) => {
          onSearch(value || undefined);
        }}
        className='max-sm:h-11 lg:w-[calc(100%-18.5rem)]'
      />
      {/* Always there, so that what a search found is announced. */}
      <p role='status' className='sr-only'>
        {text && search.data ? t('found', { count: search.data.editions.length }) : null}
      </p>
      {/* Until the first pause in typing has passed, there is nothing to show of this text. */}
      {text ? (
        found
      ) : (
        <div className='grid items-start gap-10 lg:grid-cols-[minmax(0,1fr)_16rem]'>
          <ReadingNow />
          {/* On the right of what is being read; across the page when nobody reads. */}
          <div className='min-w-0 lg:col-start-2 lg:only:col-span-2 lg:only:col-start-1'>
            <Members />
          </div>
        </div>
      )}
    </div>
  );
}
