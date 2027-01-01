import { useTranslation } from 'react-i18next';

import type { Tag } from '@shelf/contract/model';

import type { Spoilers } from './spoilers';

/** A Tag's name, blurred until pressed when it gives something away. */
export function SpoilerName({ tag, spoilers }: Readonly<{ tag: Tag; spoilers?: Spoilers }>) {
  const { t } = useTranslation();
  if (!spoilers?.isHidden(tag)) return <>{tag.name}</>;
  return (
    <button
      type='button'
      aria-label={t('spoiler.tag')}
      className='cursor-pointer rounded-sm touch-link focus-ring'
      onClick={() => {
        spoilers.reveal(tag.id);
      }}
    >
      <span aria-hidden className='blur-sm select-none'>
        {tag.name}
      </span>
    </button>
  );
}
