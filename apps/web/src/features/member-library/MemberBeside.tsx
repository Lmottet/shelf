import { useTranslation } from 'react-i18next';

import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { useMemberLibrary } from '@/domain/library-item/member';

/** A member's books as a list showed them, kept beside one of them. */
export function MemberBeside({ libraryId, ids, summary }: Readonly<{ libraryId: string; ids: readonly string[]; summary: string }>) {
  const { t } = useTranslation(['domain']);
  const library = useMemberLibrary(libraryId);
  const byId = new Map(library.data?.items.map((item) => [item.id, item]));

  return (
    <>
      <li className='tabular sticky top-0 z-20 bg-background px-2 pb-1 text-xs text-muted-foreground'>{summary}</li>
      {ids
        .flatMap((id) => byId.get(id) ?? [])
        .map(({ id, edition, reading_status: status }) => (
          <BesideEntry
            key={id}
            to='/books/$editionId'
            params={{ editionId: edition.id }}
            search={{ with: libraryId }}
            replace
            cover={<Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />}
            heading={edition.title}
            subtitle={authorNames(edition.authors)}
            note={status === 'not_started' ? null : t(`readingStatus.${status}`)}
          />
        ))}
    </>
  );
}
