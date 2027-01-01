import { Link, type LinkProps } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { useOpenFromList } from '@/capabilities/navigation/beside/use-open-from-list';
import { AddressInput } from '@/components/base/AddressInput';
import { useDebounced } from '@/hooks/use-debounced';

import { lookalikesOf } from './Lookalikes';
import { matchesOf, type Kind, type Named } from './Matches';

export interface SearchPageProps {
  q: string | undefined;
  onSearch: (q: string | undefined) => void;
}

const linkOf = {
  author: (id: string): LinkProps => ({ to: '/admin/catalogue/authors/$authorId', params: { authorId: id } }),
  series: (id: string): LinkProps => ({ to: '/admin/catalogue/series/$seriesId', params: { seriesId: id } }),
};

/** Finds an Author or a Series by name, to fix it. There is no list of them all, only of likely duplicates. */
function SearchPage({ kind, q, onSearch }: Readonly<SearchPageProps & { kind: Kind }>) {
  const { t } = useTranslation('adminCatalogue');
  const text = q?.trim() ?? '';
  const asked = useDebounced(text);
  const Matches = matchesOf[kind];
  // Ready at once: on return, what was found is still held.
  const open = useOpenFromList(true);
  const Lookalikes = lookalikesOf[kind];
  const linked = (match: Named) => (
    <Link
      id={`${kind}-${match.id}`}
      {...linkOf[kind](match.id)}
      onClick={() => {
        open(`${kind}-${match.id}`);
      }}
      className='block rounded-sm py-2.5 font-medium wrap-anywhere text-primary focus-ring hover:underline'
    >
      {match.name}
    </Link>
  );

  return (
    <div className='flex w-full max-w-2xl flex-col gap-4'>
      <AddressInput
        type='search'
        autoComplete='off'
        aria-label={t(`${kind}.search`)}
        placeholder={t(`${kind}.search`)}
        value={q ?? ''}
        onChange={(value) => {
          onSearch(value || undefined);
        }}
      />
      {text && asked ? <Matches text={asked}>{linked}</Matches> : null}
      {text ? null : <Lookalikes>{linked}</Lookalikes>}
    </div>
  );
}

export function AuthorsPage(props: Readonly<SearchPageProps>) {
  return <SearchPage kind='author' {...props} />;
}

export function SeriesListPage(props: Readonly<SearchPageProps>) {
  return <SearchPage kind='series' {...props} />;
}
