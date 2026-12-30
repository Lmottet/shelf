import { useTranslation } from 'react-i18next';

import type { MeetingReference } from '@shelf/contract/model';

/** The books and Series by name, as text: a link to a member page would leave Admin mode. */
export function ReferenceNames({ references }: Readonly<{ references: readonly MeetingReference[] }>) {
  const { t } = useTranslation('adminMeetings');
  if (references.length === 0) return null;
  return (
    <ul aria-label={t('books.chosen')} className='flex flex-col items-start gap-0.5 text-sm'>
      {references.map((reference) => {
        const { id, name } = reference.kind === 'edition' ? { id: reference.edition.id, name: reference.edition.title } : reference.series;
        return (
          <li key={id} className='font-serif font-semibold wrap-anywhere'>
            {name}
          </li>
        );
      })}
    </ul>
  );
}
