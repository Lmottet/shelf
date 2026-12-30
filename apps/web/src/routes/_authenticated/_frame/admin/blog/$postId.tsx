import '@/capabilities/unsaved-changes/i18n';
import '@/features/admin-blog/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { PostPage } from '@/features/admin-blog/PostPage';

export const Route = createFileRoute('/_authenticated/_frame/admin/blog/$postId')({
  component: PostPage,
});
