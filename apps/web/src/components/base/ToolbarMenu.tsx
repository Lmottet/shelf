import type { ReactNode } from 'react';

import { ArrowUpDown, ChevronDown } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';

/** A menu among a list's controls. `isIconOnPhone` is the sort's: an icon there, its label elsewhere. */
export function ToolbarMenu({ label, isIconOnPhone, children }: Readonly<{ label: ReactNode; isIconOnPhone?: boolean; children: ReactNode }>) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant='outline' className={isIconOnPhone ? 'max-sm:size-9 max-sm:px-0 pointer-coarse:max-sm:min-w-11' : 'max-sm:gap-1'}>
          {isIconOnPhone ? <ArrowUpDown aria-hidden className='sm:hidden' /> : null}
          <span className={isIconOnPhone ? 'max-sm:sr-only' : undefined}>{label}</span>
          <ChevronDown aria-hidden className={isIconOnPhone ? 'max-sm:hidden' : undefined} />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align='start' className='min-w-48'>
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
