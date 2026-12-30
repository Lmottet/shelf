import { positionOf } from '@/domain/series/position';
import { useSeries } from '@/domain/series/queries';
import { EditionBeside } from '@/features/library-item/EditionBeside';
import { useYours } from '@/features/library-item/yours';
import { useLanguage } from '@/libs/i18n';

import { inLanguage } from './rows';

/** A Series' books as the page listed them, kept beside one of them. */
export function SeriesBeside({ seriesId, language }: Readonly<{ seriesId: string; language: string | undefined }>) {
  const series = useSeries(seriesId);
  const yours = useYours();
  const shown = useLanguage();
  return inLanguage(series.data?.rows ?? [], language).flatMap((row) =>
    row.editions.map(({ edition }) => (
      <EditionBeside key={edition.id} edition={edition} note={[positionOf(row, shown), yours(edition.id)].filter(Boolean).join(' · ')} />
    )),
  );
}
