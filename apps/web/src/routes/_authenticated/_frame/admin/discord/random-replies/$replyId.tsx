import { createFileRoute } from '@tanstack/react-router';

import { EditRandomReply } from '@/features/discord/random-replies/RandomReplyEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/random-replies/$replyId')({
  component: EditRandomReply,
});
