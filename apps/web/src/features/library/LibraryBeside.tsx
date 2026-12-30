import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { useOwnItems } from '@/domain/library-item/queries';
import { useStatusText } from '@/features/library-item/wording';

/** Your books as a list showed them, kept beside one of them. */
export function LibraryBeside({ ids, summary }: Readonly<{ ids: readonly string[]; summary: string }>) {
  const statusText = useStatusText();
  const items = useOwnItems();
  const byId = new Map(items.data?.map((item) => [item.id, item]));

  const entries = ids
    .flatMap((id) => byId.get(id) ?? [])
    .map((item) => {
      const { edition } = item;
      return (
        <BesideEntry
          key={item.id}
          to='/books/$editionId'
          params={{ editionId: edition.id }}
          replace
          cover={<Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />}
          heading={edition.title}
          subtitle={authorNames(edition.authors)}
          note={statusText(item)}
        />
      );
    });

  return (
    <>
      <li className='tabular sticky top-0 z-20 bg-background px-2 pb-1 text-xs text-muted-foreground'>{summary}</li>
      {entries}
    </>
  );
}
