import { Link } from '@tanstack/react-router';

import { ChevronRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { useLibraries } from '@/domain/library-item/member';
import { useLanguage } from '@/libs/i18n';

/** Every other member who has a name, in alphabetical order. */
export function Members() {
  const { t } = useTranslation('group');
  const language = useLanguage();
  const libraries = useLibraries();
  const others = (libraries.data ?? [])
    .flatMap(({ id, is_own: isOwn, owner }) => (isOwn || !owner.display_name ? [] : { id, name: owner.display_name }))
    .toSorted((a, b) => a.name.localeCompare(b.name, language));

  let shown = <Loading />;
  if (libraries.isLoadingError) shown = <LoadFailure error={libraries.error} onRetry={() => void libraries.refetch()} />;
  else if (libraries.data && others.length === 0) shown = <p>{t('alone')}</p>;
  else if (libraries.data) {
    shown = (
      <ul className='grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-x-4'>
        {others.map(({ id, name }) => (
          <li key={id} className='min-w-0 border-b'>
            <Link to='/libraries/$libraryId' params={{ libraryId: id }} className='group flex items-center gap-2.5 rounded-sm py-2.5 focus-ring'>
              {/* Drawn from an attribute, so that it is no part of the name's text. */}
              <span
                aria-hidden
                data-initial={name.charAt(0).toLocaleUpperCase(language)}
                className='flex size-8 shrink-0 items-center justify-center rounded-full bg-primary-soft text-sm font-semibold text-primary-soft-foreground before:content-[attr(data-initial)]'
              />
              <span className='min-w-0 flex-1 wrap-anywhere group-hover:underline'>{name}</span>
              <ChevronRight aria-hidden className='size-4 shrink-0 text-muted-foreground' />
            </Link>
          </li>
        ))}
      </ul>
    );
  }
  return (
    <section className='flex min-w-0 flex-col gap-4'>
      <h2 className='font-serif text-2xl font-semibold tracking-tight'>{t('members')}</h2>
      {shown}
    </section>
  );
}
