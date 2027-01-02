import type { ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import type { CandidateView, Edition } from '@shelf/contract/model';

import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { positionWords } from '@/domain/series/position';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

interface BookFactsProps {
  book: Edition | CandidateView;
  seed: string;
  /** A smaller cover, where the screen has more to fit under it. */
  isCompact?: boolean;
  children: ReactNode;
}

/** What a book shows before it is added: an Edition, or what Google Books says of one. */
export function BookFacts({ book, seed, isCompact, children }: Readonly<BookFactsProps>) {
  const language = useLanguage();
  const { t } = useTranslation(['addBook', 'domain']);
  const authors = authorNames(book.authors);
  const series = 'series' in book ? book.series : [];
  const facts = [
    ...series.map((entry) => {
      const position = positionWords(entry, language);
      return position === '' ? entry.name : t('series', { name: entry.name, position });
    }),
    t(`domain:format.${book.format}`),
    book.publication_year,
    book.language ? languageName(book.language, language) : null,
  ].filter((fact) => fact != null);

  return (
    <article className='flex flex-col items-center gap-4 text-center sm:flex-row sm:items-center sm:gap-8 sm:text-left'>
      <Cover
        size={isCompact ? 'md' : 'lg'}
        title={book.title}
        author={authors}
        src={book.cover_url}
        seed={seed}
        className={isCompact ? undefined : 'sm:w-44'}
      />
      <div className='flex min-w-0 flex-col items-center gap-1 sm:items-start'>
        <h2 className='max-w-full font-serif text-2xl leading-tight font-semibold text-balance wrap-anywhere'>{book.title}</h2>
        {authors ? <p className='max-w-full wrap-anywhere'>{authors}</p> : null}
        <p className='tabular max-w-full text-sm wrap-anywhere text-muted-foreground'>{facts.join(' · ')}</p>
        <div className='mt-3 flex flex-col items-center gap-2 sm:items-start'>{children}</div>
      </div>
    </article>
  );
}
