import type { ReactNode } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition, SeriesRow } from '@shelf/contract/model';
import { formatLabelKey } from '@shelf/shared';

import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { useOpenFromList } from '@/capabilities/navigation/beside/use-open-from-list';
import { Cover } from '@/components/ui/cover';
import { useAuthor } from '@/domain/author/queries';
import { authorNames } from '@/domain/edition/author-names';
import { useEditionSearch } from '@/domain/edition/queries';
import { positionOf } from '@/domain/series/position';
import { useSeries } from '@/domain/series/queries';
import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';
import { languageName } from '@/utils/format';

const authorsOf = (edition: Edition) => authorNames(edition.authors);

function AdminEntry({ edition, note }: Readonly<{ edition: Edition; note?: string }>) {
  return (
    <BesideEntry
      to='/admin/catalogue/books/$editionId'
      params={{ editionId: edition.id }}
      replace
      cover={<Cover size='sm' title={edition.title} src={edition.cover_url} seed={edition.id} />}
      heading={edition.title}
      subtitle={authorsOf(edition)}
      note={note}
    />
  );
}

function AuthorBeside({ id }: Readonly<{ id: string }>) {
  const author = useAuthor(id);
  return author.data?.editions.map((edition) => <AdminEntry key={edition.id} edition={edition} />);
}

function SeriesBeside({ id }: Readonly<{ id: string }>) {
  const series = useSeries(id);
  const language = useLanguage();
  return series.data?.rows.flatMap((row) =>
    row.editions.map(({ edition }) => <AdminEntry key={edition.id} edition={edition} note={positionOf(row, language)} />),
  );
}

function SearchBeside({ text }: Readonly<{ text: string }>) {
  const found = useEditionSearch(text);
  return found.data?.editions.map((edition) => <AdminEntry key={edition.id} edition={edition} />);
}

/** How a book of the list is opened. Without it a row is only read, as in a merge's preview. */
type Open = ((editionId: string) => void) | undefined;

function Book({ edition, facts, authors, open }: Readonly<{ edition: Edition; facts: (string | number | null)[]; authors?: string; open: Open }>) {
  const said = facts.filter((fact) => fact != null && fact !== '').join(' · ');
  return (
    <li className='flex min-w-0 gap-3 py-3'>
      <div aria-hidden className='shrink-0 self-start'>
        <Cover size='xs' title={edition.title} src={edition.cover_url} seed={edition.id} />
      </div>
      <div className='flex min-w-0 flex-col items-start gap-0.5'>
        <h3 className='max-w-full font-serif leading-snug font-semibold wrap-anywhere'>
          {open ? (
            <Link
              id={`book-${edition.id}`}
              to='/admin/catalogue/books/$editionId'
              params={{ editionId: edition.id }}
              onClick={() => {
                open(edition.id);
              }}
              className='block rounded-sm touch-link text-primary focus-ring hover:underline'
            >
              {edition.title}
            </Link>
          ) : (
            edition.title
          )}
        </h3>
        {authors ? <p className='max-w-full text-sm wrap-anywhere'>{authors}</p> : null}
        {said ? <p className='tabular max-w-full text-sm wrap-anywhere text-muted-foreground'>{said}</p> : null}
      </div>
    </li>
  );
}

function useOpen(list: ReactNode): (editionId: string) => void {
  const open = useOpenFromList(true);
  return (editionId) => {
    open(`book-${editionId}`, { entries: list, under: '/admin/catalogue/books/' });
  };
}

export function AuthorList({ editions, open }: Readonly<{ editions: readonly Edition[]; open: Open }>) {
  const { t } = useTranslation(['adminCatalogue', 'domain']);
  const language = useLanguage();
  return (
    <ul className='divide-y border-y'>
      {editions.map((edition) => (
        <Book
          key={edition.id}
          edition={edition}
          facts={[
            edition.publication_year ?? null,
            edition.language ? languageName(edition.language, language) : null,
            t(formatLabelKey(edition.format)),
          ]}
          open={open}
        />
      ))}
    </ul>
  );
}

export function SeriesList({ rows, open }: Readonly<{ rows: readonly SeriesRow[]; open: Open }>) {
  const { t } = useTranslation(['adminCatalogue', 'domain']);
  const language = useLanguage();
  return (
    <ol className='divide-y border-y'>
      {rows.map((row) => {
        const position = positionOf(row, language);
        // A printed label too long for the gutter, such as "Hors-série", stands above its books.
        const isLong = position.length > 4;
        return (
          <li key={row.position ?? row.editions[0]?.edition.id} className={cn('flex', isLong ? 'flex-col' : 'gap-3')}>
            <p className={cn('pt-3 font-semibold wrap-anywhere', isLong ? '-mb-1' : 'tabular w-9 shrink-0 sm:w-12')}>
              <span className='sr-only'>{position ? t('position', { position }) : t('noPosition')}</span>
              <span aria-hidden>{position}</span>
            </p>
            <ul className='min-w-0 flex-1'>
              {row.editions.map(({ edition }) => (
                <Book
                  key={edition.id}
                  edition={edition}
                  authors={authorsOf(edition)}
                  facts={[
                    edition.publication_year ?? null,
                    edition.language ? languageName(edition.language, language) : null,
                    t(formatLabelKey(edition.format)),
                  ]}
                  open={open}
                />
              ))}
            </ul>
          </li>
        );
      })}
    </ol>
  );
}

/** What the Admin's search found, each with what tells one book from another. */
export function FoundBooks({ text, editions }: Readonly<{ text: string; editions: readonly Edition[] }>) {
  const { t } = useTranslation(['adminCatalogue', 'domain']);
  const language = useLanguage();
  const open = useOpen(<SearchBeside text={text} />);
  return (
    <ul className='divide-y border-y'>
      {editions.map((edition) => (
        <Book
          key={edition.id}
          edition={edition}
          authors={authorsOf(edition)}
          facts={[
            edition.publication_year ?? null,
            edition.language ? languageName(edition.language, language) : null,
            t(formatLabelKey(edition.format)),
            edition.isbn13 ? t('found.isbn', { isbn: edition.isbn13 }) : null,
            edition.is_manual && !edition.from_audible ? t('found.byHand') : null,
          ]}
          open={open}
        />
      ))}
    </ul>
  );
}

export function AuthorBooks({ id, editions }: Readonly<{ id: string; editions: readonly Edition[] }>) {
  const open = useOpen(<AuthorBeside id={id} />);
  return <AuthorList editions={editions} open={open} />;
}

export function SeriesBooks({ id, rows }: Readonly<{ id: string; rows: readonly SeriesRow[] }>) {
  const open = useOpen(<SeriesBeside id={id} />);
  return <SeriesList rows={rows} open={open} />;
}
