import type { Edition } from '@shelf/contract/model';

import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';

/** One book of an Author's or a Series' list, kept beside the one open. */
export function EditionBeside({ edition, note }: Readonly<{ edition: Edition; note: string }>) {
  return (
    <BesideEntry
      to='/books/$editionId'
      params={{ editionId: edition.id }}
      replace
      cover={<Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />}
      heading={edition.title}
      subtitle={authorNames(edition.authors)}
      note={note}
    />
  );
}
