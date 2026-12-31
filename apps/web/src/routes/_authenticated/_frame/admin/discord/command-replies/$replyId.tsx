import { createFileRoute } from '@tanstack/react-router';

import { EditCommandReply } from '@/features/discord/command-replies/CommandReplyEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/command-replies/$replyId')({
  component: EditCommandReply,
});
