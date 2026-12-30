import { getRouteApi, useNavigate } from '@tanstack/react-router';

import type { SeriesPage as Series } from '@shelf/contract/model';

import { useLeaving } from '@/capabilities/unsaved-changes/use-leaving';
import { Loaded } from '@/components/feedback/Loaded';
import { useDeleteSeries, useMergeSeries, useRenameSeries, useSeries } from '@/domain/series/queries';

import { SeriesBooks, SeriesList } from './Books';
import { EntryPage, type Entry, type ReadTarget } from './EntryPage';

const route = getRouteApi('/_authenticated/_frame/admin/catalogue/series/$seriesId');

const entryOf = (series: Series): Entry => ({
  id: series.id,
  name: series.name,
  editions: series.rows.flatMap((row) => row.editions.map((one) => one.edition)),
});

const Target: ReadTarget = ({ id, children }) => (
  <Loaded query={useSeries(id)} isOneThing>
    {(series) => children(entryOf(series), <SeriesList rows={series.rows} open={undefined} />)}
  </Loaded>
);

function Saved({ series }: Readonly<{ series: Series }>) {
  const navigate = useNavigate();
  const { isLeaving, leave } = useLeaving();
  const rename = useRenameSeries(series.id);
  const merge = useMergeSeries(series.id, (into) =>
    leave(() => navigate({ to: '/admin/catalogue/series/$seriesId', params: { seriesId: into }, replace: true })),
  );
  const remove = useDeleteSeries(series.id, () => leave(() => navigate({ to: '/admin/catalogue/series', replace: true })));

  return (
    <EntryPage
      kind='series'
      entry={entryOf(series)}
      books={<SeriesBooks id={series.id} rows={series.rows} />}
      changes={{ rename, merge, remove }}
      isLeaving={isLeaving}
      Target={Target}
    />
  );
}

function Read({ id }: Readonly<{ id: string }>) {
  return (
    <Loaded query={useSeries(id)} isOneThing>
      {(series) => <Saved series={series} />}
    </Loaded>
  );
}

/** A Series to rename, merge or delete. */
export function SeriesPage() {
  const { seriesId } = route.useParams();
  return <Read key={seriesId} id={seriesId} />;
}
