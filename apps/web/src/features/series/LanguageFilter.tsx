import { useTranslation } from 'react-i18next';

import { ToolbarMenu } from '@/components/base/ToolbarMenu';
import { DropdownMenuRadioGroup, DropdownMenuRadioItem } from '@/components/ui/dropdown-menu';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

/** The radio value that stands for no filter; no language code is empty. */
const all = '';

export function LanguageFilter({
  codes,
  picked,
  onPick,
}: Readonly<{ codes: readonly string[]; picked: string | undefined; onPick: (code: string | undefined) => void }>) {
  const { t } = useTranslation('series');
  const language = useLanguage();
  const options = codes.map((code) => ({ code, name: languageName(code, language) })).toSorted((a, b) => a.name.localeCompare(b.name, language));

  return (
    <div className='flex'>
      <ToolbarMenu
        label={
          <>
            <span className='text-muted-foreground'>{t('language')}</span> {picked === undefined ? t('allLanguages') : languageName(picked, language)}
          </>
        }
      >
        <DropdownMenuRadioGroup
          value={picked ?? all}
          onValueChange={(value) => {
            onPick(value === all ? undefined : value);
          }}
        >
          <DropdownMenuRadioItem value={all} className='max-sm:min-h-11'>
            {t('allLanguages')}
          </DropdownMenuRadioItem>
          {options.map(({ code, name }) => (
            <DropdownMenuRadioItem key={code} value={code} className='max-sm:min-h-11'>
              {name}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </ToolbarMenu>
    </div>
  );
}
