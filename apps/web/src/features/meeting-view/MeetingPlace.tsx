import type { MeetingSummary } from '@shelf/contract/model';

/** Where a Meeting is: its place, its link, or both. */
export function MeetingPlace({ meeting }: Readonly<{ meeting: MeetingSummary }>) {
  const { place, link } = meeting;
  return (
    <>
      {place ? <p className='max-w-full text-sm wrap-anywhere'>{place}</p> : null}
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
