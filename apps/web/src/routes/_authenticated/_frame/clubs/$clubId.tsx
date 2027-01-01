import { createFileRoute } from '@tanstack/react-router';

import { ClubPage } from '@/features/meetings/ClubPage';

export const Route = createFileRoute('/_authenticated/_frame/clubs/$clubId')({
  component: ClubPage,
});
