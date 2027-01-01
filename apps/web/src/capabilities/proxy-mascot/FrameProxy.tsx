import { useIsLargeOnPage } from './large-on-page';
import { ProxyMascot } from './ProxyMascot';

/**
 * Proxy on a framed page, placed by CSS alone: from 1280 px fixed at the foot of the left margin,
 * below that, and on a page wider than the column (`data-wide-page`), at the end of the page.
 */
export function FrameProxy() {
  if (useIsLargeOnPage()) return null;
  return (
    // In the margin, its width shrinks him rather than let him reach what is written (the page's own
    // padding stays between), and only he takes clicks, not the box around him.
    <div
      data-spot='frame'
      className='flex px-3 sm:pt-8 print:hidden xl:[main:not(:has([data-wide-page]))_&]:pointer-events-none xl:[main:not(:has([data-wide-page]))_&]:fixed xl:[main:not(:has([data-wide-page]))_&]:bottom-4 xl:[main:not(:has([data-wide-page]))_&]:left-0 xl:[main:not(:has([data-wide-page]))_&]:z-10 xl:[main:not(:has([data-wide-page]))_&]:w-[calc((100%-var(--container-column))/2)] xl:[main:not(:has([data-wide-page]))_&]:justify-center xl:[main:not(:has([data-wide-page]))_&]:px-0 xl:[main:not(:has([data-wide-page]))_&]:pt-0 xl:[main:not(:has([data-wide-page]))_&]:*:pointer-events-auto'
    >
      <ProxyMascot small className='w-28 min-w-0 sm:w-36' />
    </div>
  );
}
