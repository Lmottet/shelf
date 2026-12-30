import { useTranslation } from 'react-i18next';

import { AddressInput } from '@/components/base/AddressInput';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { useEditionSearch } from '@/domain/edition/queries';
import { useDebounced } from '@/hooks/use-debounced';

import { FoundBooks } from './Books';
import type { SearchPageProps } from './SearchPage';

function Results({ text }: Readonly<{ text: string }>) {
  const { t } = useTranslation('adminCatalogue');
  const found = useEditionSearch(text, { keepsPrevious: true });
  if (found.isLoadingError) return <LoadFailure error={found.error} onRetry={() => void found.refetch()} />;
  if (!found.data) return <Loading />;
  const { editions, more } = found.data;
  return (
    <section aria-labelledby='found' className='flex flex-col gap-2'>
      <h2 id='found' className='sr-only'>
        {t('found.results')}
      </h2>
      {/* What a search found is announced. */}
      <p role='status' className={editions.length === 0 ? undefined : 'sr-only'}>
        {editions.length === 0 ? t('found.none') : t('found.found', { count: editions.length })}
      </p>
      {editions.length > 0 ? <FoundBooks text={text} editions={editions} /> : null}
      {more ? <p className='text-sm text-muted-foreground'>{t('found.more', { count: editions.length })}</p> : null}
    </section>
  );
}

/** Finds a book to correct, among every book. */
export function BooksPage({ q, onSearch }: Readonly<SearchPageProps>) {
  const { t } = useTranslation('adminCatalogue');
  const text = q?.trim() ?? '';
  const asked = useDebounced(text);

  return (
    <div className='flex w-full max-w-2xl flex-col gap-4'>
      <AddressInput
        type='search'
        autoComplete='off'
        aria-label={t('found.search')}
        placeholder={t('found.search')}
        value={q ?? ''}
        onChange={(value) => {
          onSearch(value || undefined);
        }}
        className='max-sm:h-11'
      />
      {text && asked ? <Results text={asked} /> : null}
    </div>
  );
}
