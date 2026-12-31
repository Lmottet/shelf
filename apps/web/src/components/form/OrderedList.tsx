import { useEffect, useRef, type ReactNode } from 'react';

import { ArrowDown, ArrowUp, X } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { cn } from '@/utils/cn';

interface OrderedListProps<Item> {
  items: readonly Item[];
  onChange: (items: Item[]) => void;
  keyOf: (item: Item) => string;
  /** The names of a row's three buttons. */
  labels: (item: Item) => { up: string; down: string; remove: string };
  /** What a row shows, between its number and its buttons. */
  children: (item: Item) => ReactNode;
  /** A removed row takes its button, and the focus, with it: the caller puts the focus somewhere. */
  onRemoved: () => void;
  'aria-label'?: string;
  'aria-labelledby'?: string;
  rowClassName?: string;
}

/** A numbered list whose rows can be moved up and down, and removed. */
export function OrderedList<Item>({ items, onChange, keyOf, labels, children, onRemoved, rowClassName, ...named }: Readonly<OrderedListProps<Item>>) {
  const listRef = useRef<HTMLOListElement>(null);
  const refocusRef = useRef<string>(null);

  // A row moved takes its buttons with it, which drops the focus.
  useEffect(() => {
    if (!refocusRef.current) return;
    listRef.current?.querySelector<HTMLElement>(`[data-move="${CSS.escape(refocusRef.current)}"]`)?.focus();
    refocusRef.current = null;
  }, [items]);

  if (items.length === 0) return null;

  const move = (from: number, by: -1 | 1) => {
    const to = from + by;
    const moved = items[from];
    if (moved === undefined || to < 0 || to >= items.length) return;
    refocusRef.current = `${keyOf(moved)}:${by}`;
    onChange(items.toSpliced(from, 1).toSpliced(to, 0, moved));
  };

  return (
    <ol ref={listRef} {...named} className='flex flex-col divide-y border-y'>
      {items.map((item, index) => {
        const key = keyOf(item);
        const names = labels(item);
        return (
          <li key={key} className={cn('flex items-center gap-3', rowClassName)}>
            <span className='tabular w-5 shrink-0 text-right text-sm text-muted-foreground'>{index + 1}</span>
            {children(item)}
            <span className='flex shrink-0'>
              {([-1, 1] as const).map((by) => (
                <Button
                  key={by}
                  type='button'
                  variant='ghost'
                  size='icon-sm'
                  className='aria-disabled:opacity-40'
                  isTouchSized
                  data-move={`${key}:${by}`}
                  aria-label={by === -1 ? names.up : names.down}
                  // Not `disabled`, which would drop the focus of one that reached the end.
                  aria-disabled={index + by < 0 || index + by >= items.length}
                  onClick={() => {
                    move(index, by);
                  }}
                >
                  {by === -1 ? <ArrowUp aria-hidden /> : <ArrowDown aria-hidden />}
                </Button>
              ))}
              <Button
                type='button'
                variant='ghost'
                size='icon-sm'
                isTouchSized
                aria-label={names.remove}
                onClick={() => {
                  onChange(items.filter((other) => other !== item));
                  onRemoved();
                }}
              >
                <X aria-hidden />
              </Button>
            </span>
          </li>
        );
      })}
    </ol>
  );
}
