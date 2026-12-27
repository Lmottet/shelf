import { createFileRoute } from '@tanstack/react-router';

import { NewTrigger } from '@/features/discord/triggers/TriggerEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/triggers/new')({
  component: NewTrigger,
});
