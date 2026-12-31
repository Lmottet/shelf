import { createFileRoute } from '@tanstack/react-router';

import { NewCommandReply } from '@/features/discord/command-replies/CommandReplyEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/command-replies/new')({
  component: NewCommandReply,
});
