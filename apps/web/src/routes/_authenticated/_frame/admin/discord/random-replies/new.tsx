import { createFileRoute } from '@tanstack/react-router';

import { NewRandomReply } from '@/features/discord/random-replies/RandomReplyEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/random-replies/new')({
  component: NewRandomReply,
});
