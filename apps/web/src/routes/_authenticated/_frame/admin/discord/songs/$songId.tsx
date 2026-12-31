import { createFileRoute } from '@tanstack/react-router';

import { EditSong } from '@/features/discord/songs/SongEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/songs/$songId')({
  component: EditSong,
});
