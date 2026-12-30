import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';

import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { OwnItemsFailure } from '@/features/library-item/OwnItemsFailure';
import { useYours } from '@/features/library-item/yours';
import { YoursBadge } from '@/features/library-item/YoursBadge';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

/** Books Hexbound already has, each with enough to tell two apart. */
export function Matches({ editions, onPick }: Readonly<{ editions: readonly Edition[]; onPick: (edition: Edition) => void }>) {
  const language = useLanguage();
  const { t } = useTranslation('domain');
  const yoursOf = useYours();
  return (
    <>
      <OwnItemsFailure />
      <ul className='flex flex-col divide-y rounded-lg border bg-card'>
        {editions.map((edition) => {
          const authors = authorNames(edition.authors);
          const facts = [
            edition.publication_year,
            edition.language ? languageName(edition.language, language) : null,
            t(`format.${edition.format}`),
          ].filter((fact) => fact != null);
          const yours = yoursOf(edition.id);
          return (
            <li key={edition.id}>
              <button
                type='button'
                className='flex w-full items-center gap-3 p-2.5 text-left focus-ring hover:bg-accent'
                onClick={() => {
                  onPick(edition);
                }}
              >
                <span aria-hidden>
                  <Cover size='xs' title={edition.title} src={edition.cover_url} seed={edition.id} />
                </span>
                <span className='flex min-w-0 flex-col wrap-anywhere'>
                  <span className='font-serif font-semibold'>{edition.title}</span>
                  {authors ? <span className='text-sm'>{authors}</span> : null}
                  <span className='tabular text-xs text-muted-foreground'>{facts.join(' · ')}</span>
                  {yours ? <YoursBadge mark={yours} /> : null}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </>
  );
}
