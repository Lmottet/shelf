import { Languages } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { isLanguage, languages, type Language } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { chooseLanguage, shownLanguage } from '@/libs/i18n';

interface LanguageSwitcherProps {
  /** What a pick does; by default it only changes the language on this browser. */
  onChoose?: (language: Language) => void;
  /** Where there is room, the language is named rather than coded. */
  isNamed?: boolean;
}

/** Lets the User pick French or English: on /profile, where it is saved to the User, and on pages outside the frame. */
export function LanguageSwitcher({ onChoose, isNamed = false }: Readonly<LanguageSwitcherProps>) {
  const { t, i18n } = useTranslation();
  const current = shownLanguage(i18n);
  const name = t(`language.names.${current}`);
  // In the DOM as shown (not uppercased by CSS), so the accessible name starts with the visible text.
  const code = current.toUpperCase();

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant='ghost' className='max-sm:px-2' aria-label={t('language.switcher', { code, language: name })}>
          <Languages aria-hidden />
          <span>{isNamed ? name : code}</span>
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align='end'>
        <DropdownMenuRadioGroup
          value={current}
          onValueChange={(value) => {
            if (value === current || !isLanguage(value)) return;
            if (onChoose) onChoose(value);
            else chooseLanguage(i18n, value);
          }}
        >
          {languages.map((language) => (
            <DropdownMenuRadioItem key={language} value={language} lang={language}>
              {t(`language.names.${language}`)}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
