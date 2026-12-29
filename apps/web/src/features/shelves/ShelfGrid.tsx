import type { ReactNode } from 'react';

/** The shelves: as many books across as fit, three on a phone. */
export function ShelfGrid({ children }: Readonly<{ children: ReactNode }>) {
  return (
    <ul className='-mx-2 grid grid-cols-3 gap-y-8 overflow-x-clip pt-1 pb-2 max-[22rem]:grid-cols-2 sm:grid-cols-[repeat(auto-fill,minmax(10rem,1fr))]'>
      {children}
    </ul>
  );
}
