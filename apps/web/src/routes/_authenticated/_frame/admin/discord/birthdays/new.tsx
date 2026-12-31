import { createFileRoute } from '@tanstack/react-router';

import { NewBirthday } from '@/features/discord/birthdays/BirthdayEditor';

export const Route = createFileRoute('/_authenticated/_frame/admin/discord/birthdays/new')({
  component: NewBirthday,
});
