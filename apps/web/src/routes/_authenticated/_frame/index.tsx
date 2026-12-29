import '@/capabilities/unsaved-changes/i18n';
import '@/components/i18n';
import '@/features/home/i18n';
import '@/features/meeting-view/i18n';
import '@/features/library-item/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { Home } from '@/features/home/Home';

export const Route = createFileRoute('/_authenticated/_frame/')({
  component: Home,
});
