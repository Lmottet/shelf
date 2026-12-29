import { useState } from 'react';

import type { Tag } from '@shelf/contract/model';

/** Which of someone else's spoiler Tags have been pressed, for this visit only. */
export interface Spoilers {
  isHidden: (tag: Tag) => boolean;
  reveal: (tagId: string) => void;
}

export function useSpoilers(): Spoilers {
  const [shown, setShown] = useState<ReadonlySet<string>>(() => new Set());
  return {
    isHidden: (tag) => tag.is_spoiler && !shown.has(tag.id),
    reveal: (tagId) => {
      setShown((before) => new Set(before).add(tagId));
    },
  };
}
