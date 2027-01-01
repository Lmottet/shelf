import { getRouteApi } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { AuthorPage as Author, Edition } from '@shelf/contract/model';
import { formatLabelKey } from '@shelf/shared';

import { BackLink } from '@/capabilities/navigation/BackLink';
import { useOpenFromList } from '@/capabilities/navigation/beside/use-open-from-list';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { useAuthor } from '@/domain/author/queries';
import { BookRow } from '@/features/library-item/BookRow';
import { OwnItemsFailure } from '@/features/library-item/OwnItemsFailure';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

import { AuthorBeside } from './AuthorBeside';

const route = getRouteApi('/_authenticated/_frame/authors/$authorId');

function Books({ author }: Readonly<{ author: Author }>) {
  const { t } = useTranslation(['author', 'domain']);
  const language = useLanguage();
  const open = useOpenFromList(true);
  const facts = (edition: Edition) => [
    edition.publication_year,
    edition.language ? languageName(edition.language, language) : null,
    // Paper is what most books are: only the other formats are said.
    edition.format === 'physical' ? null : t(formatLabelKey(edition.format)),
  ];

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
                  open(linkId, { entries: <AuthorBeside authorId={author.id} />, under: '/books/' });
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
      <BackLink to='library' />
      <Loaded query={author} isOneThing>
        {(found) => <Books author={found} />}
      </Loaded>
    </div>
  );
}
