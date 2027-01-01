import { useState } from 'react';

import { getRouteApi } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';

import { WithBeside } from '@/capabilities/navigation/beside/Beside';
import { isNothingThere, Loaded } from '@/components/feedback/Loaded';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { useEdition } from '@/domain/edition/queries';
import { useMemberLibrary } from '@/domain/library-item/member';
import { useOwnItems } from '@/domain/library-item/queries';

import { Identity } from './About';
import { Actions } from './Actions';
import { Holders } from './Holders';
import { TheirCopy } from './TheirCopy';
import { YourCopy } from './YourCopy';
import { YourStrip } from './YourStrip';

const route = getRouteApi('/_authenticated/_frame/books/$editionId');

/** Someone else's copy when the address names a person who has the book, else yours. */
function Book({ edition, libraryId }: Readonly<{ edition: Edition; libraryId: string | undefined }>) {
  const [isAsking, setIsAsking] = useState(false);
  const items = useOwnItems();
  const library = useMemberLibrary(libraryId);
  const theirs = library.data?.library.is_own ? undefined : library.data?.items.find((item) => item.edition.id === edition.id);
  // A person whose Library doesn't have the book, or no such Library, is ignored.
  const isIgnored = libraryId === undefined || (library.data ? !theirs : isNothingThere(library.error));
  const mine = items.data?.find((held) => held.edition.id === edition.id);

  let shown = null;
  if (libraryId !== undefined && theirs && library.data) {
    shown = (
      <div className='flex flex-col gap-8'>
        <YourStrip edition={edition} onAsk={setIsAsking} />
        <TheirCopy key={libraryId} libraryId={libraryId} name={library.data.library.owner.display_name} item={theirs} />
      </div>
    );
  } else if (!isIgnored) {
    shown = library.error ? <LoadFailure error={library.error} onRetry={() => void library.refetch()} /> : <Loading />;
  }
  // Your copy does not wait on theirs, nor go with it.
  // A failed read again leaves their copy shown.
  const isYours = isIgnored || library.isLoadingError;

  return (
    // Each thing once: narrow, the cover beside the title; wide, a rail that stays, with who has the book.
    <div className='grid grid-cols-[auto_minmax(0,1fr)] items-start gap-x-4 gap-y-5 @xl:grid-cols-[11rem_minmax(0,1fr)] @xl:grid-rows-[auto_1fr] @xl:gap-x-8 @4xl:grid-cols-[15rem_minmax(0,1fr)]'>
      <div className='col-start-2 row-start-1 flex min-w-0 flex-col items-start gap-3 @xl:flex-row @xl:justify-between'>
        <Identity edition={edition} />
        {/* Once it is known whether you have the book: the menu would close on finding out. */}
        {items.isPending ? null : (
          <Actions
            edition={edition}
            item={isYours ? mine : undefined}
            onBorrowed={() => {
              setIsAsking(true);
            }}
          />
        )}
      </div>
      <div className='col-span-2 row-start-2 min-w-0 @xl:col-span-1 @xl:col-start-2'>
        {shown}
        {/* Kept, so that something typed in it is still there on coming back. */}
        <div hidden={!isYours} className={shown && isYours ? 'mt-5' : undefined}>
          <YourCopy edition={edition} isAsking={isAsking} onAsk={setIsAsking} />
        </div>
      </div>
      <div className='contents @xl:sticky @xl:top-4 @xl:col-start-1 @xl:row-span-2 @xl:row-start-1 @xl:flex @xl:flex-col @xl:gap-5 @xl:self-start'>
        <Cover
          size='page'
          title={edition.title}
          author={authorNames(edition.authors)}
          src={edition.cover_url}
          seed={edition.id}
          className='col-start-1 row-start-1 w-24 @xl:w-full'
        />
        <div className='col-span-2 row-start-3 border-t pt-4 empty:hidden'>
          <Holders editionId={edition.id} />
        </div>
      </div>
    </div>
  );
}

/** One book: what it is, your copy or someone else's, and who in the group has it. */
export function BookPage() {
  const { t } = useTranslation('book');
  const { editionId } = route.useParams();
  const { with: libraryId } = route.useSearch();
  const edition = useEdition(editionId);
  useDocumentTitle(edition.data?.title ?? t('title'));

  return (
    // What "Actions" is placed against on a phone, in the row of the way back.
    <div className='relative'>
      <WithBeside parent={libraryId ? 'circle' : 'library'}>
        {/* Not a container on a phone, which would keep "Actions" inside it. */}
        <div key={editionId} className='w-full min-w-0 sm:@container'>
          <Loaded query={edition} isOneThing>
            {(book) => <Book edition={book} libraryId={libraryId} />}
          </Loaded>
        </div>
      </WithBeside>
    </div>
  );
}
