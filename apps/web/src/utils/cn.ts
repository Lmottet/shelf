import { clsx, type ClassValue } from 'clsx';
import { extendTailwindMerge } from 'tailwind-merge';

// `--container-column` in index.css: without this, `max-w-column` would not be seen as a width.
const twMerge = extendTailwindMerge({ extend: { theme: { container: ['column'] } } });

/** Joins class names, letting later Tailwind classes win (shadcn's helper). */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
