import type { ReactNode } from 'react';

/** The title of a page. */
export function PageTitle({ children }: Readonly<{ children: ReactNode }>) {
  return <h1 className='text-4xl leading-[1.15] font-semibold tracking-tight'>{children}</h1>;
}
