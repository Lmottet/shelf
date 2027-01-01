import { useId, type ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import type { Lookalike } from '@shelf/contract/model';

import { Loaded } from '@/components/feedback/Loaded';
import { useAuthorLookalikes } from '@/domain/author/queries';
import { useSeriesLookalikes } from '@/domain/series/queries';

interface ListProps {
  /** What a name is, inside its list item. */
  children: (one: Lookalike) => ReactNode;
}

function Groups({ groups, children }: Readonly<ListProps & { groups: readonly Lookalike[][] }>) {
  const { t } = useTranslation('adminCatalogue');
  const headingId = useId();
  if (groups.length === 0) return null;
  return (
    <section aria-labelledby={headingId} className='flex flex-col gap-2'>
      <h2 id={headingId} className='font-serif text-2xl font-semibold tracking-tight'>
        {t('lookalikes.title')}
      </h2>
      <p className='text-sm text-muted-foreground'>{t('lookalikes.hint')}</p>
      <ul className='divide-y border-y'>
        {groups.map((group) => (
          <li key={group[0]?.id}>
            <ul className='py-1'>
              {group.map((one) => (
                <li key={one.id} className='flex items-baseline justify-between gap-3'>
                  {children(one)}
                  <span className='tabular shrink-0 text-sm text-muted-foreground'>{t('lookalikes.books', { count: one.books })}</span>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>
    </section>
  );
}

function AuthorLookalikes(props: Readonly<ListProps>) {
  return <Loaded query={useAuthorLookalikes()}>{(groups) => <Groups groups={groups} {...props} />}</Loaded>;
}

function SeriesLookalikes(props: Readonly<ListProps>) {
  return <Loaded query={useSeriesLookalikes()}>{(groups) => <Groups groups={groups} {...props} />}</Loaded>;
}

export const lookalikesOf = { author: AuthorLookalikes, series: SeriesLookalikes };
