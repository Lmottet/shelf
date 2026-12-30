import { getRouteApi } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { AuthorPage as Author, Edition } from '@shelf/contract/model';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { useAuthor } from '@/domain/author/queries';
import { BookRow } from '@/features/library-item/BookRow';
import { OwnItemsFailure } from '@/features/library-item/OwnItemsFailure';
import { useReturnToOpened } from '@/features/shelves/use-return-to-opened';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

import { AuthorBeside } from './AuthorBeside';

const route = getRouteApi('/_authenticated/_frame/authors/$authorId');

function Books({ author }: Readonly<{ author: Author }>) {
  const { t } = useTranslation('author');
  const language = useLanguage();
  const { keep } = useBeside();
  const remember = useReturnToOpened(true);
  const facts = (edition: Edition) => [edition.publication_year, edition.language ? languageName(edition.language, language) : null];

  return (
    <>
      <PageTitle>{author.name}</PageTitle>
      {author.editions.length === 0 ? (
        <p>{t('empty')}</p>
      ) : (
        <>
          <OwnItemsFailure />
          <ul className='divide-y border-y'>
            {author.editions.map((edition) => (
              <BookRow
                key={edition.id}
                edition={edition}
                facts={facts(edition)}
                onOpen={(linkId) => {
                  remember(linkId);
                  keep(<AuthorBeside authorId={author.id} />, '/books/');
                }}
              />
            ))}
          </ul>
        </>
      )}
    </>
  );
}

/** An Author's books, and which of them are yours. */
export function AuthorPage() {
  const { t } = useTranslation('author');
  const { authorId } = route.useParams();
  const author = useAuthor(authorId);
  // The name from here too: the heading's own title is set before this one.
  useDocumentTitle(author.data?.name ?? t('title'));

  return (
    <div key={authorId} className='flex w-full max-w-3xl min-w-0 flex-col gap-6'>
      <Loaded query={author} isOneThing>
        {(found) => <Books author={found} />}
      </Loaded>
    </div>
  );
}
