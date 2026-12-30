import { Fragment } from 'react';

import { getRouteApi, Link } from '@tanstack/react-router';

import { useWatch } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';

import { WithBeside } from '@/capabilities/navigation/beside/Beside';
import { DirtyProvider } from '@/capabilities/unsaved-changes/Dirty';
import { Loaded } from '@/components/feedback/Loaded';
import { PageTitle } from '@/components/layout/PageTitle';
import { useDocumentTitle } from '@/components/layout/use-document-title';
import { Cover } from '@/components/ui/cover';
import { useEdition } from '@/domain/edition/queries';
import { useDebounced } from '@/hooks/use-debounced';

import { BookForm, useBookForm } from './BookForm';
import { BookSeries } from './BookSeries';

const route = getRouteApi('/_authenticated/_frame/admin/catalogue/books/$editionId');

function Book({ edition }: Readonly<{ edition: Edition }>) {
  const { t } = useTranslation('adminCatalogue');
  const form = useBookForm(edition);
  // The cover follows the address being typed, to be checked before it is saved.
  const typed = useDebounced(useWatch({ control: form.control, name: 'cover' }).trim());
  const preview = typed === (edition.cover_url ?? '') || /^https:\/\/\S+$/.test(typed) ? typed : null;

  return (
    <div className='flex flex-col gap-6'>
      <div className='flex flex-col gap-1.5'>
        <PageTitle>{edition.title}</PageTitle>
        {edition.authors.length > 0 ? (
          <p className='wrap-anywhere'>
            {edition.authors.map((author, index) => (
              <Fragment key={author.id}>
                {index > 0 ? ', ' : null}
                <Link
                  to='/admin/catalogue/authors/$authorId'
                  params={{ authorId: author.id }}
                  className='rounded-sm font-medium text-primary underline underline-offset-4 focus-ring'
                >
                  {author.name}
                </Link>
              </Fragment>
            ))}
          </p>
        ) : null}
        {edition.is_manual ? <p className='text-sm text-muted-foreground'>{t('book.byHand')}</p> : null}
      </div>
      {/* The cover above the form, or beside it where there is room. */}
      <div className='grid grid-cols-[minmax(0,1fr)] items-start gap-6 lg:grid-cols-[11rem_minmax(0,1fr)] lg:gap-8'>
        <div className='lg:sticky lg:top-4'>
          <Cover
            size='md'
            title={edition.title}
            author={edition.authors.map((author) => author.name).join(', ')}
            src={preview}
            seed={edition.id}
            className='w-24 lg:w-full'
          />
        </div>
        <div className='flex max-w-xl min-w-0 flex-col gap-8'>
          <BookForm edition={edition} form={form} />
          <BookSeries edition={edition} />
        </div>
      </div>
    </div>
  );
}

/** One book, to be corrected for everyone. */
export function BookPage() {
  const { t } = useTranslation('adminCatalogue');
  const { editionId } = route.useParams();
  const edition = useEdition(editionId);
  // Also the book’s title: held already, its page is drawn at once, and this would rename it after.
  useDocumentTitle(edition.data?.title ?? t('book.pageTitle'));

  return (
    <WithBeside>
      {/* A book chosen beside this one starts afresh. */}
      <div key={editionId} className='w-full max-w-4xl min-w-0'>
        <Loaded query={edition} isOneThing>
          {(book) => (
            <DirtyProvider>
              <Book edition={book} />
            </DirtyProvider>
          )}
        </Loaded>
      </div>
    </WithBeside>
  );
}
