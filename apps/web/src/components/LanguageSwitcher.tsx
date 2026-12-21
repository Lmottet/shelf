import { Languages } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { isLanguage, languages, type Language } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { chooseLanguage } from '@/lib/i18n';

/** Lets the User pick French or English (in the header and on /login). The choice is kept on this browser. */
export function LanguageSwitcher() {
  const { t, i18n } = useTranslation();
  const current: Language = isLanguage(i18n.resolvedLanguage) ? i18n.resolvedLanguage : 'fr';
  const name = t(`language.names.${current}`);
  // In the DOM as shown (not uppercased by CSS), so the accessible name starts with the visible text.
  const code = current.toUpperCase();

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant='ghost' className='max-sm:px-2' aria-label={t('language.switcher', { code, language: name })}>
          <Languages aria-hidden />
          <span>{code}</span>
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align='end'>
        <DropdownMenuRadioGroup
          value={current}
          onValueChange={(value) => {
            if (isLanguage(value)) chooseLanguage(i18n, value);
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
