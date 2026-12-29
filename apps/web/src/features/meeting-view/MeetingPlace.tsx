import { MapPin } from 'lucide-react';

import type { MeetingSummary } from '@shelf/contract/model';

/** Where a Meeting is: its place, its link, or both. */
export function MeetingPlace({ meeting }: Readonly<{ meeting: MeetingSummary }>) {
  const { place, link } = meeting;
  return (
    <>
      {place ? (
        <p className='flex max-w-full items-start gap-1.5 text-sm'>
          <MapPin aria-hidden className='mt-0.5 size-4 shrink-0 text-muted-foreground' />
          <span className='min-w-0 wrap-anywhere'>{place}</span>
        </p>
      ) : null}
      {link ? (
        <p className='max-w-full text-sm'>
          <a href={link} target='_blank' rel='noreferrer' className='rounded-sm break-all text-primary focus-ring hover:underline max-sm:py-2'>
            {link}
          </a>
        </p>
      ) : null}
    </>
  );
}
