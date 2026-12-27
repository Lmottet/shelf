import { createFileRoute } from '@tanstack/react-router';

import { EditTrigger } from '@/features/discord/triggers/TriggerEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/triggers/$triggerId')({
  component: EditTrigger,
});
