import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { listSongs } from '@shelf/contract';
import { songList } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { unwrap } from '@/libs/api';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';

const route = getRouteApi('/_authenticated/_frame/admin/discord/songs/');

export function useSongs() {
  return useQuery(songList.options((signal) => unwrap(listSongs({ signal }))));
}

/** Every Song, by name. */
export function Songs() {
  const { t } = useTranslation('discord');
  const { q = '' } = route.useSearch();
  const navigate = route.useNavigate();
  const songs = useSongs();

  return (
    <ContentList
      title={t('songs.title')}
      empty={t('songs.empty')}
      create={
        <Button asChild>
          <Link to='/admin/discord/songs/new'>{t('songs.create')}</Link>
        </Button>
      }
      query={songs}
      texts={(song) => [song.name, song.body]}
      filter={q}
      onFilter={(filter) => void navigate({ search: { q: filter || undefined }, replace: true })}
      row={(song) => (
        <div className='flex flex-col gap-1'>
          <Link to='/admin/discord/songs/$songId' params={{ songId: song.id }} className='font-medium wrap-break-word underline'>
            {song.name}
          </Link>
          <p className='text-muted-foreground line-clamp-2 text-sm wrap-break-word whitespace-pre-line'>{song.body}</p>
          <ScopeSummary scope={song} />
        </div>
      )}
    />
  );
}
