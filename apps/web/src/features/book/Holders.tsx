import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { EditionOwner, OtherHolder, SameTomeEdition } from '@shelf/contract/model';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Badge } from '@/components/ui/badge';
import { useHolders } from '@/domain/edition/queries';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

import { Section, textLink } from './Parts';

/** Those who own an Edition, and apart from them those who borrowed it or want it. Each leads to their copy. */
function People({ editionId, owners, others }: Readonly<{ editionId: string; owners: EditionOwner[]; others: OtherHolder[] }>) {
  const { t } = useTranslation('book');
  const person = (libraryId: string, name: string | null | undefined, note: string | null) => (
    <li key={libraryId} className='flex flex-wrap items-center gap-2'>
      <Link
        to='/books/$editionId'
        params={{ editionId }}
        search={{ with: libraryId }}
        className={`${textLink} wrap-anywhere aria-[current]:-mx-2 aria-[current]:bg-accent aria-[current]:px-2 aria-[current]:font-semibold aria-[current]:text-foreground max-sm:py-2.5`}
      >
        {name ?? t('aMember')}
      </Link>
      {note ? <Badge>{note}</Badge> : null}
    </li>
  );
  return (
    <>
      {owners.length > 0 ? (
        <ul aria-label={t('owners')} className='flex flex-col gap-1'>
          {owners.map((owner) => person(owner.library_id, owner.user.display_name, owner.lent ? t('isLent') : null))}
        </ul>
      ) : null}
      {others.length > 0 ? (
        <ul aria-label={t('others')} className='flex flex-col gap-1 border-t pt-2'>
          {others.map((other) => person(other.library_id, other.user.display_name, t(other.ownership === 'borrowed' ? 'hasBorrowed' : 'wants')))}
        </ul>
      ) : null}
    </>
  );
}

const isHeld = (entry: SameTomeEdition) => entry.owners.length + entry.others.length > 0;

/** Who in the group has this book, or the same tome in another edition. */
export function Holders({ editionId }: Readonly<{ editionId: string }>) {
  const { t } = useTranslation(['book', 'domain']);
  const language = useLanguage();
  const holders = useHolders(editionId);
  if (holders.isError && !holders.data) {
    // Headed, so that it says what failed.
    return (
      <Section level={2} title={t('whoHasIt')}>
        <LoadFailure error={holders.error} onRetry={() => void holders.refetch()} />
      </Section>
    );
  }
  if (!holders.data) return <Loading />;
  const { owners, others, same_tome: sameTome } = holders.data;
  const editions = sameTome.filter((entry) => isHeld(entry));
  if (owners.length + others.length + editions.length === 0) return null;

  return (
    <Section level={2} title={t('whoHasIt')}>
      <People editionId={editionId} owners={owners} others={others} />
      {editions.map(({ edition, owners, others }) => (
        <div key={edition.id} className='flex flex-col gap-2 pt-2'>
          <h3 className='text-sm wrap-anywhere text-muted-foreground'>
            <span className='font-serif text-base font-semibold text-foreground'>{edition.title}</span>
            {[t(`domain:format.${edition.format}`), edition.language ? languageName(edition.language, language) : null, edition.publication_year]
              .filter((fact) => fact != null)
              .map((fact) => ` · ${fact}`)
              .join('')}
          </h3>
          <People editionId={edition.id} owners={owners} others={others} />
        </div>
      ))}
    </Section>
  );
}
