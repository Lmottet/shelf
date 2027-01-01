import type { ComponentProps, ReactNode } from 'react';

import { AddressInput } from '@/components/base/AddressInput';
import { ToolbarMenu } from '@/components/base/ToolbarMenu';
import { DropdownMenuRadioGroup, DropdownMenuRadioItem } from '@/components/ui/dropdown-menu';
import { cn } from '@/utils/cn';

/** The controls of a list, stuck to the top while it scrolls. `below` takes a row of its own under them. */
export function ListToolbar({ children, below }: Readonly<{ children: ReactNode; below?: ReactNode }>) {
  return (
    <div className='sticky top-0 z-20 -mx-2 -my-2 flex flex-col gap-2 bg-background p-2'>
      <div className='flex flex-wrap gap-1.5 sm:gap-2'>{children}</div>
      {below}
    </div>
  );
}

/** The list's search: what is left of the row on a phone, 20rem from 640 px. */
export function ToolbarSearch({ className, ...props }: ComponentProps<typeof AddressInput>) {
  return <AddressInput type='search' className={cn('min-w-0 flex-1 sm:w-80 sm:flex-none', className)} {...props} />;
}

interface SortMenuProps<S extends string> {
  /** "Sort:", before the name of the sort. */
  label: string;
  sort: S;
  sorts: readonly S[];
  /** The sort that goes unsaid on a phone: the one a list has before anyone picks. */
  byDefault: S;
  name: (sort: S) => string;
  onSort: (sort: S) => void;
}

/** An icon on a phone, where a line under the controls then says a sort that is not the default. */
export function SortMenu<S extends string>({ label, sort, sorts, byDefault, name, onSort }: Readonly<SortMenuProps<S>>) {
  return (
    <>
      <ToolbarMenu
        isIconOnPhone
        label={
          <>
            <span className='text-muted-foreground'>{label}</span> {name(sort)}
          </>
        }
      >
        <DropdownMenuRadioGroup
          value={sort}
          onValueChange={(value) => {
            const picked = sorts.find((one) => one === value);
            if (picked) onSort(picked);
          }}
        >
          {sorts.map((one) => (
            <DropdownMenuRadioItem key={one} value={one}>
              {name(one)}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </ToolbarMenu>
      {/* Readers hear it on the button. */}
      {sort === byDefault ? null : (
        <p aria-hidden className='order-last w-full text-sm text-muted-foreground sm:hidden'>
          {label} {name(sort)}
        </p>
      )}
    </>
  );
}
