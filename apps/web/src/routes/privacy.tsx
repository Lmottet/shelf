import '@/components/i18n';
import '@/features/privacy/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { PrivacyPage } from '@/features/privacy/PrivacyPage';

// Public, at a fixed address: Google's sign-in screen links here.
export const Route = createFileRoute('/privacy')({
  component: PrivacyPage,
});
