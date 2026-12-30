import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { useOwnQuotes } from '@/domain/library-item/record';

/** Your Quotes as the list showed them, kept beside one of their books. */
export function QuotesBeside({ ids }: Readonly<{ ids: readonly string[] }>) {
  const quotes = useOwnQuotes();
  const byId = new Map(quotes.data?.map((quote) => [quote.id, quote]));

  return ids
    .flatMap((id) => byId.get(id) ?? [])
    .map(({ id, text, edition }) => (
      <BesideEntry
        key={id}
        entryKey={id}
        to='/books/$editionId'
        params={{ editionId: edition.id }}
        replace
        cover={<Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />}
        heading={edition.title}
        subtitle={authorNames(edition.authors)}
        // One line of the passage tells two Quotes of a book apart.
        note={text.length > 60 ? `${text.slice(0, 60).trimEnd()}…` : text}
      />
    ));
}
