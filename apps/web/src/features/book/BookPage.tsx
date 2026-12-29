import { Fragment } from 'react';

import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';
import { isNotFound } from '@shelf/shared';

import { WithBeside } from '@/capabilities/navigation/beside/Beside';
import { Loaded } from '@/components/feedback/Loaded';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Cover } from '@/components/ui/cover';
import { useEdition } from '@/domain/edition/queries';
import { useMemberLibrary } from '@/domain/library-item/member';

import { About } from './About';
import { DirtyProvider } from './Dirty';
import { Holders } from './Holders';
import { textLink } from './Parts';
import { TheirCopy } from './TheirCopy';
import { YourCopy } from './YourCopy';
import { YourStrip } from './YourStrip';

const route = getRouteApi('/_authenticated/_frame/books/$editionId');

function Header({ edition }: Readonly<{ edition: Edition }>) {
  useDocumentTitle(edition.title);
  const authors = edition.authors.map((author) => author.name).join(', ');
  return (
    <div className='flex items-center gap-4 sm:gap-8'>
      <Cover size='lg' title={edition.title} author={authors} src={edition.cover_url} seed={edition.id} className='max-sm:w-28' />
      <div className='flex min-w-0 flex-col gap-2'>
        <h1 className='text-2xl leading-tight font-semibold tracking-tight text-balance wrap-anywhere sm:text-4xl'>{edition.title}</h1>
        {edition.authors.length > 0 ? (
          <p className='wrap-anywhere'>
            {edition.authors.map((author, index) => (
              <Fragment key={author.id}>
                {index > 0 ? ', ' : null}
                <Link to='/authors/$authorId' params={{ authorId: author.id }} className={textLink}>
                  {author.name}
                </Link>
              </Fragment>
            ))}
          </p>
        ) : null}
      </div>
    </div>
  );
}

/** Someone else's copy when the address names a person who has the book, else yours. */
function Copy({ edition, libraryId }: Readonly<{ edition: Edition; libraryId: string | undefined }>) {
  const library = useMemberLibrary(libraryId);
  const theirs = library.data?.library.is_own ? undefined : library.data?.items.find((item) => item.edition.id === edition.id);
  // A person whose Library doesn't have the book, or no such Library, is ignored.
  const isIgnored = libraryId === undefined || (library.data ? !theirs : isNotFound(library.error));
  let shown = null;
  if (libraryId !== undefined && theirs && library.data) {
    shown = (
      <div className='flex flex-col gap-8'>
        <YourStrip editionId={edition.id} />
        <TheirCopy key={libraryId} editionId={edition.id} libraryId={libraryId} name={library.data.library.owner.display_name} item={theirs} />
      </div>
    );
  } else if (!isIgnored) {
    shown = library.error ? <LoadFailure error={library.error} onRetry={() => void library.refetch()} /> : <Loading />;
  }
  return (
    <>
      {shown}
      {/* Kept, so that something typed in it is still there on coming back. */}
      <div hidden={!isIgnored}>
        <YourCopy edition={edition} />
      </div>
    </>
  );
}

/** One book: what it is, your copy or someone else's, and who in the group has it. */
export function BookPage() {
  const { t } = useTranslation('book');
  const { editionId } = route.useParams();
  const { with: libraryId } = route.useSearch();
  const edition = useEdition(editionId);
  useDocumentTitle(t('title'));

  return (
    <WithBeside>
      <div key={editionId} className='flex w-full max-w-3xl min-w-0 flex-col gap-10'>
        <Loaded query={edition}>
          {(book) => (
            <DirtyProvider>
              <Header edition={book} />
              <Copy edition={book} libraryId={libraryId} />
              <About edition={book} />
              <Holders editionId={book.id} />
            </DirtyProvider>
          )}
        </Loaded>
      </div>
    </WithBeside>
  );
}
