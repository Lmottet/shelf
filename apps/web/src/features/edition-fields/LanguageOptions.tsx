import { NativeSelectOption } from '@/components/ui/native-select';
import { useLanguage } from '@/libs/i18n';
import { bookLanguages } from '@/utils/book-languages';
import { languageName } from '@/utils/format';

/** The languages a book can be in, inside a select, by name. */
export function LanguageOptions({ saved }: Readonly<{ saved?: string }>) {
  const language = useLanguage();
  // A language nobody can pick by hand stays offered, or saving would drop it.
  const codes = saved && !bookLanguages.includes(saved) ? [...bookLanguages, saved] : bookLanguages;
  return codes
    .map((code) => ({ code, name: languageName(code, language) }))
    .toSorted((a, b) => a.name.localeCompare(b.name, language))
    .map(({ code, name }) => (
      <NativeSelectOption key={code} value={code}>
        {name}
      </NativeSelectOption>
    ));
}
