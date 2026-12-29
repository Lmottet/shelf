import { User } from 'lucide-react';

import { Badge } from '@/components/ui/badge';

/** The mark saying where you stand with a book, set apart from what is said of the book or of someone else. */
export function YoursBadge({ mark, id }: Readonly<{ mark: string; id?: string }>) {
  return (
    <Badge id={id} variant='outline' className='text-left whitespace-normal text-foreground'>
      <User aria-hidden />
      {mark}
    </Badge>
  );
}
