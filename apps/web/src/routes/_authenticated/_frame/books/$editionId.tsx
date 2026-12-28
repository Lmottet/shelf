import { createFileRoute } from '@tanstack/react-router';

import { BookPage } from '@/features/book/BookPage';

export const Route = createFileRoute('/_authenticated/_frame/books/$editionId')({
  component: Page,
});

function Page() {
  const { editionId } = Route.useParams();
  return <BookPage editionId={editionId} />;
}
