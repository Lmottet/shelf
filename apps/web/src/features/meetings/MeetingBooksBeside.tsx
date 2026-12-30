import { useMeeting } from '@/domain/meeting/queries';
import { EditionBeside } from '@/features/library-item/EditionBeside';
import { useYours } from '@/features/library-item/yours';

/** A Meeting's books, kept beside one of them. */
export function MeetingBooksBeside({ meetingId }: Readonly<{ meetingId: string }>) {
  const meeting = useMeeting(meetingId);
  const yours = useYours();
  return (meeting.data?.references ?? []).map((reference) =>
    reference.kind === 'edition' ? (
      <EditionBeside key={reference.edition.id} edition={reference.edition} note={yours(reference.edition.id) ?? ''} />
    ) : null,
  );
}
