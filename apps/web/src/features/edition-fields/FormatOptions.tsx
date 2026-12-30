import { useTranslation } from 'react-i18next';

import type { Format } from '@shelf/contract/model';
import { formatLabelKey } from '@shelf/shared';

import { NativeSelectOption } from '@/components/ui/native-select';

const formats: readonly Format[] = ['physical', 'ebook', 'audio'];

/** The Formats to choose from, inside a select. */
export function FormatOptions() {
  const { t } = useTranslation(['domain']);
  return formats.map((value) => (
    <NativeSelectOption key={value} value={value}>
      {t(formatLabelKey(value))}
    </NativeSelectOption>
  ));
}
