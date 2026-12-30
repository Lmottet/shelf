import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import type { EditionHolders } from '@shelf/contract/model';

import { Loaded } from '@/components/feedback/Loaded';
import { Badge } from '@/components/ui/badge';
import { useHolders } from '@/domain/edition/queries';
import { useOwnItems } from '@/domain/library-item/queries';
import { useLanguage } from '@/libs/i18n';
import { formatList } from '@/utils/format';

/** The members who own this Edition; if none does, a line for those who own another of the same tome. */
function Others({ owners, sameTome }: Readonly<{ owners: EditionHolders['owners']; sameTome: EditionHolders['same_tome'] }>) {
  const { t } = useTranslation('addBook');
  const language = useLanguage();
  const headingId = useId();
  const nameOf = (owner: EditionHolders['owners'][number]) => owner.user.display_name ?? t('scan.holders.aMember');

  if (owners.length === 0) {
    // One who has several of them is named once.
    const names = new Map(sameTome.flatMap((entry) => entry.owners).map((owner) => [owner.library_id, nameOf(owner)]));
    if (names.size === 0) return null;
    const list = formatList(Array.from(names.values()), language);
    return <p className='max-w-full text-sm wrap-anywhere'>{t('scan.holders.otherEdition', { count: names.size, names: list })}</p>;
  }

  return (
    <div className='flex max-w-full flex-col items-center gap-1 text-sm sm:items-start'>
      <p id={headingId} className='text-muted-foreground'>
        {t('scan.holders.owners')}
      </p>
      <ul aria-labelledby={headingId} className='flex max-w-full flex-col items-center gap-1 sm:items-start'>
        {owners.map((owner) => (
          <li key={owner.library_id} className='flex max-w-full items-center gap-2'>
            <span className='min-w-0 wrap-anywhere'>{nameOf(owner)}</span>
            {owner.lent ? <Badge>{t('scan.holders.lent')}</Badge> : null}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Read from your own items, which every add and change of ownership keeps up to date. */
function Mine({ editionId }: Readonly<{ editionId: string }>) {
  const { t } = useTranslation(['addBook', 'libraryItem']);
  const items = useOwnItems();
  return (
    <Loaded query={items}>
      {(yours) => {
        const held = yours.find((item) => item.edition.id === editionId);
        return <p className='font-medium'>{held ? t(`libraryItem:add.have.${held.ownership}`) : t('scan.holders.none')}</p>;
      }}
    </Loaded>
  );
}

function Members({ editionId }: Readonly<{ editionId: string }>) {
  const holders = useHolders(editionId);
  return <Loaded query={holders}>{(held) => <Others owners={held.owners} sameTome={held.same_tome} />}</Loaded>;
}

/** On the scan card: whether you have the book, and who else does. Neither waits for the other. */
export function CardHolders({ editionId }: Readonly<{ editionId: string }>) {
  return (
    <>
      <Mine editionId={editionId} />
      <Members editionId={editionId} />
    </>
  );
}
