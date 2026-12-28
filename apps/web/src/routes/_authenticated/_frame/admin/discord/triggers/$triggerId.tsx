import '@/components/i18n';
import '@/features/discord/i18n';
import '@/capabilities/unsaved-changes/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { EditTrigger } from '@/features/discord/triggers/TriggerEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/triggers/$triggerId')({
  component: EditTrigger,
});
