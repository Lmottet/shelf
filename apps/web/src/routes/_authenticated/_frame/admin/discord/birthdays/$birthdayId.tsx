import '@/components/i18n';
import '@/features/discord/i18n';
import '@/capabilities/unsaved-changes/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { EditBirthday } from '@/features/discord/birthdays/BirthdayEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/birthdays/$birthdayId')({
  component: EditBirthday,
});
