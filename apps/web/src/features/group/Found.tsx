import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { OwnedEdition } from '@shelf/contract/model';
import { formatLabelKey } from '@shelf/shared';

import { useOpenFromList } from '@/capabilities/navigation/beside/use-open-from-list';
import { EmptyState } from '@/components/feedback/EmptyState';
import { Loaded } from '@/components/feedback/Loaded';
import { Button } from '@/components/ui/button';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { useOwnedSearch } from '@/domain/edition/queries';
import { useLibraries } from '@/domain/library-item/member';
import { OwnItemsFailure } from '@/features/library-item/OwnItemsFailure';
import { useYours } from '@/features/library-item/yours';
import { YoursBadge } from '@/features/library-item/YoursBadge';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

import { foundId } from './book-link';
import { FoundBeside } from './GroupBeside';

interface FoundBookProps {
  book: OwnedEdition;
  yours: string | null;
  ownLibraryId: string | undefined;
  onOpen: (linkId: string) => void;
}

/** One book found: what it is, and who owns it, each leading to their copy. */
function FoundBook({ book, yours, ownLibraryId, onOpen }: Readonly<FoundBookProps>) {
  const { t } = useTranslation(['group', 'domain']);
  const language = useLanguage();
  const { edition, owners } = book;
  // What tells two Editions of one book apart; paper is what most are.
  const facts = [
    edition.format === 'physical' ? null : t(formatLabelKey(edition.format)),
    edition.language ? languageName(edition.language, language) : null,
  ].filter((fact) => fact !== null);
  const authors = authorNames(edition.authors);
  const id = foundId(edition.id);
  const open = () => {
    onOpen(id);
  };

  return (
    <li className='flex min-w-0 gap-3 border-b py-3'>
      {/* The title is the link to announce; the cover is the same one for a pointer. */}
      <Link to='/books/$editionId' params={{ editionId: edition.id }} onClick={open} tabIndex={-1} aria-hidden className='self-start'>
        <Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />
      </Link>
      <div className='flex min-w-0 flex-col items-start gap-1'>
        <h2 className='max-w-full font-serif text-base leading-snug font-semibold wrap-anywhere sm:text-lg'>
          <Link
            id={id}
            to='/books/$editionId'
            params={{ editionId: edition.id }}
            onClick={open}
            className='block rounded-sm touch-link focus-ring hover:underline'
          >
            {edition.title}
          </Link>
        </h2>
        {authors ? <p className='max-w-full text-sm wrap-anywhere text-muted-foreground'>{authors}</p> : null}
        {facts.length > 0 ? <p className='text-sm text-muted-foreground'>{facts.join(' · ')}</p> : null}
        {yours ? <YoursBadge mark={yours} /> : null}
        <ul aria-label={t('owners', { title: edition.title })} className='flex flex-wrap gap-x-4 gap-y-1 text-sm'>
          {owners.map((owner) => (
            <li key={owner.item_id} className='wrap-anywhere'>
              <Link
                to='/books/$editionId'
                params={{ editionId: edition.id }}
                search={{ with: owner.library_id }}
                onClick={open}
                className='rounded-sm touch-link font-medium text-primary underline underline-offset-4 focus-ring pointer-coarse:inline-block'
              >
                {owner.library_id === ownLibraryId ? t('you') : (owner.user.display_name ?? t('aMember'))}
              </Link>
              {owner.lent ? <span className='text-muted-foreground'> · {t('lent')}</span> : null}
            </li>
          ))}
        </ul>
      </div>
    </li>
  );
}

/** "Does anyone have this?": the books found, in the place of the rest of the page. */
export function Found({ text, onClear }: Readonly<{ text: string; onClear: () => void }>) {
  const { t } = useTranslation('group');
  const found = useOwnedSearch(text);
  const libraries = useLibraries();
  const yoursOf = useYours();
  const open = useOpenFromList(found.data !== undefined);

  const own = libraries.data?.find((library) => library.is_own)?.id;
  const content = ({ editions, more }: NonNullable<typeof found.data>) => (
    <section aria-label={t('results')} aria-busy={found.isPlaceholderData}>
      <OwnItemsFailure />
      {editions.length === 0 ? (
        <EmptyState message={t('nothing')}>
          <Button variant='outline' onClick={onClear}>
            {t('clear')}
          </Button>
        </EmptyState>
      ) : (
        <ul className='grid gap-x-8 md:grid-cols-2'>
          {editions.map((book) => (
            <FoundBook
              key={book.edition.id}
              book={book}
              yours={yoursOf(book.edition.id)}
              ownLibraryId={own}
              onOpen={(linkId) => {
                open(linkId, { entries: <FoundBeside text={text} />, under: '/books/' });
              }}
            />
          ))}
        </ul>
      )}
      {more ? <p className='pt-4 text-sm text-muted-foreground'>{t('more', { count: editions.length })}</p> : null}
    </section>
  );

  return <Loaded query={found}>{content}</Loaded>;
}
