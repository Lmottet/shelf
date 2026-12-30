import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { useOwnedSearch } from '@/domain/edition/queries';
import { useReadingNow } from '@/domain/library-item/member';

const namesOf = (authors: readonly { name: string }[]) => authorNames(authors);

/** What a search found, kept beside one of the books. */
export function FoundBeside({ text }: Readonly<{ text: string }>) {
  const found = useOwnedSearch(text);
  return (found.data?.editions ?? []).map(({ edition }) => (
    <BesideEntry
      key={edition.id}
      to='/books/$editionId'
      params={{ editionId: edition.id }}
      replace
      cover={<Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />}
      heading={edition.title}
      subtitle={namesOf(edition.authors)}
    />
  ));
}

/** What the others are reading, kept beside one of the books. */
export function ReadingBeside() {
  const reading = useReadingNow();
  return (reading.data ?? []).flatMap((person) =>
    person.books.map(({ edition, item_id: itemId }) => (
      <BesideEntry
        key={itemId}
        entryKey={itemId}
        to='/books/$editionId'
        params={{ editionId: edition.id }}
        search={{ with: person.library_id }}
        replace
        cover={<Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />}
        heading={edition.title}
        subtitle={namesOf(edition.authors)}
        note={person.user.display_name}
      />
    )),
  );
}
