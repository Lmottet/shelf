import '@/components/i18n';
import '@/features/library-item/i18n';
import '@/features/member-library/i18n';
import '@/features/shelves/i18n';
import '@/features/stats-view/i18n';

import { createFileRoute } from '@tanstack/react-router';

import { preloadMemberLibrary } from '@/domain/library-item/member';
import { MemberLayout } from '@/features/member-library/MemberLayout';

export const Route = createFileRoute('/_authenticated/_frame/libraries/$libraryId')({
  loader: ({ context, params }) => {
    preloadMemberLibrary(context.queryClient, params.libraryId);
  },
  component: Page,
});

function Page() {
  const { libraryId } = Route.useParams();
  return <MemberLayout libraryId={libraryId} />;
}
