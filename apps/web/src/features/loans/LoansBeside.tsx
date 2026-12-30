import { useTranslation } from 'react-i18next';

import { BesideEntry } from '@/capabilities/navigation/beside/BesideEntry';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';
import { useBorrowedLoans, useOwnLoans } from '@/domain/loan/queries';
import { useLanguage } from '@/libs/i18n';
import { formatDay } from '@/utils/format';

import { groupLoans, type LoanRow } from './rows';

export interface LoanIds {
  lent: readonly string[];
  borrowed: readonly string[];
  history: readonly string[];
}

const groups = ['lent', 'borrowed', 'history'] as const;

/** The Loans as the page listed them, kept beside one of their books. */
export function LoansBeside({ ids }: Readonly<{ ids: LoanIds }>) {
  const { t } = useTranslation('loans');
  const language = useLanguage();
  const own = useOwnLoans();
  const borrowed = useBorrowedLoans();
  const live = groupLoans(own.data ?? [], borrowed.data ?? [], new Set());
  const byId = new Map([...live.lent, ...live.borrowed, ...live.history].map((row) => [row.id, row]));

  const note = (row: LoanRow) => {
    const who = t(row.way === 'lent' ? 'lentTo' : 'borrowedFrom', { name: row.person || t('someMember') });
    if (row.returned_on) return `${who} · ${t('returnedOn', { date: formatDay(row.returned_on, language) })}`;
    return row.started_on ? `${who} · ${t('since', { date: formatDay(row.started_on, language) })}` : who;
  };

  return groups.map((group) => {
    const rows = ids[group].flatMap((id) => byId.get(id) ?? []);
    if (rows.length === 0) return null;
    return (
      <li key={group}>
        <p className='px-2 pt-2 pb-1 text-xs font-medium text-muted-foreground'>{t(group)}</p>
        <ul className='flex flex-col gap-1'>
          {rows.map((row) => (
            <BesideEntry
              key={row.id}
              entryKey={row.id}
              to='/books/$editionId'
              params={{ editionId: row.edition.id }}
              replace
              cover={<Cover size='sm' title={row.edition.title} src={row.edition.cover_url} seed={row.edition.id} />}
              heading={row.edition.title}
              subtitle={authorNames(row.edition.authors)}
              note={note(row)}
            />
          ))}
        </ul>
      </li>
    );
  });
}
