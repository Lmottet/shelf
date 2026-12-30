import '@/capabilities/unsaved-changes/i18n';
import '@/features/admin-blog/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { AdminBlogPage } from '@/features/admin-blog/AdminBlogPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/blog/')({
  component: AdminBlogPage,
});
