import { useQuery } from '@tanstack/react-query';

import { createSong, deleteSong, listSongs, replaceSong, type SongInput } from '@shelf/contract';
import { songList } from '@shelf/shared';

import { unwrap } from '@/libs/api';

export function useSongs() {
  return useQuery(songList.options((signal) => unwrap(listSongs({ signal }))));
}

/** Replaces the Song with this id, or creates one. */
export function saveSong(id: string | undefined, input: SongInput) {
  return id === undefined ? unwrap(createSong(input)) : unwrap(replaceSong(id, input));
}

export function removeSong(id: string) {
  return unwrap(deleteSong(id));
}
