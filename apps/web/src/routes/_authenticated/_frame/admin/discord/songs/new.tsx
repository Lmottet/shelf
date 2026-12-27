import { createFileRoute } from '@tanstack/react-router';

import { NewSong } from '@/features/discord/songs/SongEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/songs/new')({
  component: NewSong,
});
