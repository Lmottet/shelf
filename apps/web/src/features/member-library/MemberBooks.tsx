import { useTranslation } from 'react-i18next';

import { useMemberLibrary } from '@/domain/library-item/member';
import type { MemberCriteria } from '@/features/shelves/criteria';

import { MemberShelves } from './MemberShelves';
import { sorted } from './shelved';

interface TabProps {
  libraryId: string;
  criteria: MemberCriteria;
  onSearch: (change: MemberCriteria) => void;
}

/** The search and sort alone: the Wishlist has no filters. */
const unfiltered = ({ q, sort }: MemberCriteria): MemberCriteria => ({ q, sort });

/** The Library's own address: their books, or their Wishlist when they have nothing else. */
export function MemberBooks({ libraryId, criteria, onSearch }: Readonly<TabProps>) {
  const { t } = useTranslation('memberLibrary');
  // The layout around has waited for it.
  const items = useMemberLibrary(libraryId).data?.items ?? [];
  const { owned, wished, reading } = sorted(items);
  const hasBooks = owned.length > 0 || reading.length > 0;
  return !hasBooks && wished.length === 0 ? (
    <p>{t('noOwned')}</p>
  ) : (
    <MemberShelves
      libraryId={libraryId}
      items={items}
      list={hasBooks ? 'library' : 'wishlist'}
      criteria={hasBooks ? criteria : unfiltered(criteria)}
      onSearch={onSearch}
    />
  );
}

export function MemberWishlist({ libraryId, criteria, onSearch }: Readonly<TabProps>) {
  const { t } = useTranslation('memberLibrary');
  const items = useMemberLibrary(libraryId).data?.items ?? [];
  return sorted(items).wished.length === 0 ? (
    <p>{t('noWished')}</p>
  ) : (
    <MemberShelves libraryId={libraryId} items={items} list='wishlist' criteria={unfiltered(criteria)} onSearch={onSearch} />
  );
}
