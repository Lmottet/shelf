import { useId } from 'react';

import { Check } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { cn } from '@/utils/cn';

import { tagColors } from './tag-colors';

const chosen = 'ring-2 ring-ring ring-offset-2 ring-offset-background';

/** One colour among the swatches, or any other one from the browser's picker. */
export function ColorChoice({ value, onChange }: Readonly<{ value: string; onChange: (color: string) => void }>) {
  const { t } = useTranslation('adminCatalogue');
  const groupId = useId();
  const current = value.toLowerCase();
  const isOther = tagColors.every((color) => color.value !== current);

  return (
    <fieldset className='flex flex-col gap-2'>
      <legend className='mb-2 text-sm font-medium'>{t('tag.color')}</legend>
      <div className='flex flex-wrap gap-2.5'>
        {tagColors.map((color) => (
          <label key={color.value} className='cursor-pointer'>
            <input
              type='radio'
              name={groupId}
              value={color.value}
              aria-label={t(`tag.colors.${color.name}`)}
              className='peer sr-only'
              checked={current === color.value}
              onChange={() => {
                onChange(color.value);
              }}
            />
            {/* The swatch is the colour itself: data, not a token. */}
            <span
              aria-hidden
              className={cn(
                'flex size-8 items-center justify-center rounded-full text-cover-ink peer-focus-visible:outline-2 peer-focus-visible:outline-offset-4 peer-focus-visible:outline-ring pointer-coarse:size-11',
                current === color.value && chosen,
              )}
              style={{ backgroundColor: color.value }}
            >
              {current === color.value ? <Check className='size-4' /> : null}
            </span>
          </label>
        ))}
      </div>
      <label className='flex w-fit cursor-pointer items-center gap-2.5 text-sm pointer-coarse:min-h-11'>
        <input
          type='color'
          className={cn(
            'size-8 cursor-pointer appearance-none rounded-full border-0 bg-transparent p-0 focus-ring pointer-coarse:size-11 [&::-moz-color-swatch]:rounded-full [&::-moz-color-swatch]:border-0 [&::-webkit-color-swatch]:rounded-full [&::-webkit-color-swatch]:border-0 [&::-webkit-color-swatch-wrapper]:p-0',
            isOther && chosen,
          )}
          value={current}
          onChange={(event) => {
            onChange(event.target.value);
          }}
        />
        {t('tag.otherColor')}
      </label>
    </fieldset>
  );
}
