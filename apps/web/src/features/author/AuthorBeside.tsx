import { useAuthor } from '@/domain/author/queries';
import { EditionBeside } from '@/features/library-item/EditionBeside';
import { useYours } from '@/features/library-item/yours';

/** An Author's books, kept beside one of them. */
export function AuthorBeside({ authorId }: Readonly<{ authorId: string }>) {
  const author = useAuthor(authorId);
  const yours = useYours();
  return (author.data?.editions ?? []).map((edition) => (
    <EditionBeside
      key={edition.id}
      edition={edition}
      note={[edition.publication_year, yours(edition.id)].filter((part) => part != null).join(' · ')}
    />
  ));
}
