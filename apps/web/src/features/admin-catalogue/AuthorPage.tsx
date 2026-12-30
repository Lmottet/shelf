import { getRouteApi, useNavigate } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { AuthorPage as Author } from '@shelf/contract/model';

import { useLeaving } from '@/capabilities/unsaved-changes/use-leaving';
import { Loaded } from '@/components/feedback/Loaded';
import { useAuthor, useDeleteAuthor, useMergeAuthor, useRenameAuthor } from '@/domain/author/queries';

import { AuthorBooks, AuthorList } from './Books';
import { EntryPage, type ReadTarget } from './EntryPage';

const route = getRouteApi('/_authenticated/_frame/admin/catalogue/authors/$authorId');

const Target: ReadTarget = ({ id, children }) => (
  <Loaded query={useAuthor(id)} isOneThing>
    {(author) => children(author, <AuthorList editions={author.editions} open={undefined} />)}
  </Loaded>
);

function Saved({ author }: Readonly<{ author: Author }>) {
  const { t } = useTranslation('adminCatalogue');
  const navigate = useNavigate();
  const { isLeaving, leave } = useLeaving();
  const rename = useRenameAuthor(author.id);
  const merge = useMergeAuthor(author.id, (into) =>
    leave(() => navigate({ to: '/admin/catalogue/authors/$authorId', params: { authorId: into }, replace: true })),
  );
  const remove = useDeleteAuthor(author.id, () => leave(() => navigate({ to: '/admin/catalogue/authors', replace: true })));

  return (
    <EntryPage
      kind='author'
      entry={author}
      books={<AuthorBooks id={author.id} editions={author.editions} />}
      changes={{ rename, merge, remove }}
      isLeaving={isLeaving}
      Target={Target}
      // The API deletes only an Author no book lists.
      kept={author.editions.length > 0 ? t('author.delete.listed') : undefined}
    />
  );
}

function Read({ id }: Readonly<{ id: string }>) {
  return (
    <Loaded query={useAuthor(id)} isOneThing>
      {(author) => <Saved author={author} />}
    </Loaded>
  );
}

/** An Author to rename, merge or delete. */
export function AuthorPage() {
  const { authorId } = route.useParams();
  return <Read key={authorId} id={authorId} />;
}
