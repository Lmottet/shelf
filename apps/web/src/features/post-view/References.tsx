import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import type { BlogReference, EditionCard } from '@shelf/contract/model';

import { Cover } from '@/components/ui/cover';
import { positionWords } from '@/domain/series/position';
import { useLanguage } from '@/libs/i18n';
import { formatDay, formatList } from '@/utils/format';

function Book({ edition }: Readonly<{ edition: EditionCard }>) {
  const { t } = useTranslation('postView');
  const language = useLanguage();
  const authors = edition.authors.map((author) => author.name);
  const series = edition.series.map((entry) => {
    const position = positionWords(entry, language);
    return position === '' ? entry.name : `${entry.name}, ${position}`;
  });
  return (
    <li className='flex min-w-0 gap-4 py-4'>
      <Cover size='card' isStatic title={edition.title} src={edition.cover_url} seed={edition.id} />
      <div className='flex min-w-0 flex-col gap-1'>
        <h3 className='font-serif text-lg leading-snug font-semibold wrap-anywhere'>{edition.title}</h3>
        {authors.length > 0 ? <p className='text-sm wrap-anywhere'>{formatList(authors, language)}</p> : null}
        {series.map((line) => (
          <p key={line} className='tabular text-sm wrap-anywhere text-muted-foreground'>
            {line}
          </p>
        ))}
        {edition.publication_year ? <p className='tabular text-sm text-muted-foreground'>{edition.publication_year}</p> : null}
        {/* The BnF's licence: its source and the day, wherever its data is shown. */}
        {edition.bnf_retrieved_on ? (
          <p className='text-sm text-muted-foreground'>{t('bnf', { date: formatDay(edition.bnf_retrieved_on, language) })}</p>
        ) : null}
      </div>
    </li>
  );
}

function Name({ name, kind }: Readonly<{ name: string; kind: 'series' | 'author' }>) {
  const { t } = useTranslation('postView');
  return (
    <li className='flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 py-4'>
      <h3 className='min-w-0 text-lg leading-snug font-semibold wrap-anywhere'>{name}</h3>
      <p className='text-sm text-muted-foreground'>{t(kind)}</p>
    </li>
  );
}

/** What a Post points to, in the Admin's order. None is a link: every page it would lead to asks to sign in. */
export function References({ references }: Readonly<{ references: readonly BlogReference[] }>) {
  const { t } = useTranslation('postView');
  const headingId = useId();
  if (references.length === 0) return null;
  return (
    <section aria-labelledby={headingId} className='flex flex-col gap-3'>
      <h2 id={headingId} className='font-serif text-2xl font-semibold tracking-tight'>
        {t('mentioned')}
      </h2>
      <ul className='divide-y border-t'>
        {references.map((reference) => {
          switch (reference.kind) {
            case 'edition': {
              return <Book key={reference.edition.id} edition={reference.edition} />;
            }
            case 'series': {
              return <Name key={reference.series.id} kind='series' name={reference.series.name} />;
            }
            case 'author': {
              return <Name key={reference.author.id} kind='author' name={reference.author.name} />;
            }
          }
        })}
      </ul>
    </section>
  );
}
