import { useId, type ReactNode } from 'react';

import { useTranslation } from 'react-i18next';

import type { Counted } from '@shelf/contract/model';

import { Loaded } from '@/components/feedback/Loaded';
import { useAuthorLookalikes } from '@/domain/author/queries';
import { useSeriesLookalikes } from '@/domain/series/queries';

import { WithCount } from './WithCount';

interface ListProps {
  /** What a name is, inside its list item. */
  children: (one: Counted) => ReactNode;
}

function Groups({ groups, children }: Readonly<ListProps & { groups: readonly Counted[][] }>) {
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
                <li key={one.id}>
                  <WithCount books={one.books}>{children(one)}</WithCount>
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
