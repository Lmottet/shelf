import '@/components/i18n';
import '@/features/discord/i18n';
import '@/capabilities/unsaved-changes/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { EditRandomReply } from '@/features/discord/random-replies/RandomReplyEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/random-replies/$replyId')({
  component: EditRandomReply,
});
