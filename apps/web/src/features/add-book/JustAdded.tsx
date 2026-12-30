import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Cover } from '@/components/ui/cover';
import { isLenderUnknown } from '@/features/library-item/use-take-book';

import { useAdded } from './Added';

/** The books added since you opened the page, newest first, on one shelf. */
export function JustAdded({ onAsk }: Readonly<{ onAsk: (itemId: string) => void }>) {
  const { t } = useTranslation('addBook');
  const { books, asking } = useAdded();
  const [newest] = books;

  return (
    <>
      {/* Says what the shelf shows to who cannot see it. */}
      <p role='status' className='sr-only'>
        {newest ? t('added', { title: newest.title }) : null}
      </p>
      {newest ? (
        <section aria-labelledby='just-added'>
          <h2 id='just-added' className='mb-3 font-serif text-2xl font-semibold'>
            {t('justAdded')}
          </h2>
          {/* The ledge scrolls with the books, so that they stay standing on it. */}
          <div className='overflow-x-auto'>
            <div className='w-max min-w-full'>
              <ul className='flex items-end gap-5 px-2 pt-1'>
                {books.map((book) => (
                  <li key={book.itemId} className='flex w-24 shrink-0 flex-col items-center gap-2'>
                    <Badge variant='primary' className='text-center whitespace-normal'>
                      {book.loan?.lenderName ? t('borrowedFrom', { name: book.loan.lenderName }) : t(`how.${book.how}`)}
                    </Badge>
                    {isLenderUnknown(book.how, book.loan) && asking !== book.itemId ? (
                      <Button
                        variant='link'
                        size='sm'
                        className='h-auto whitespace-normal max-sm:min-h-11'
                        aria-label={t('whoLentBook', { title: book.title })}
                        onClick={() => {
                          onAsk(book.itemId);
                        }}
                      >
                        {t('whoLent')}
                      </Button>
                    ) : null}
                    <Link
                      to='/books/$editionId'
                      params={{ editionId: book.editionId }}
                      className='rounded-sm focus-ring'
                      aria-label={t('addedBook', { title: book.title, how: t(`how.${book.how}`) })}
                    >
                      <Cover size='md' title={book.title} author={book.author} src={book.cover} seed={book.editionId} />
                    </Link>
                  </li>
                ))}
              </ul>
              <div aria-hidden className='h-3 rounded-xs bg-linear-to-b from-shelf to-shelf-edge' />
            </div>
          </div>
        </section>
      ) : null}
    </>
  );
}
