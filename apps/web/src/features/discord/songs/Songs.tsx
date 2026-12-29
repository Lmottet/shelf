import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';
import { useSongs } from '@/domain/discord-content/queries';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';

const route = getRouteApi('/_authenticated/_frame/admin/discord/songs/');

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
          <p className='line-clamp-2 text-sm wrap-break-word whitespace-pre-line text-muted-foreground'>{song.body}</p>
          <ScopeSummary scope={song} />
        </div>
      )}
    />
  );
}
