import { useIsLargeOnPage } from './large-on-page';
import { ProxyMascot } from './ProxyMascot';

/**
 * Proxy on a framed page, placed by CSS alone: from 1280 px fixed at the foot of the left margin,
 * below that at the end of the page.
 */
export function FrameProxy() {
  if (useIsLargeOnPage()) return null;
  return (
    // In the margin, its width shrinks him rather than let him reach what is written (the page's own
    // padding stays between), and only he takes clicks, not the box around him.
    <div
      data-spot='frame'
      className='flex px-3 sm:pt-8 xl:pointer-events-none xl:fixed xl:bottom-4 xl:left-0 xl:z-10 xl:w-[calc((100%-64rem)/2)] xl:justify-center xl:px-0 xl:pt-0 xl:*:pointer-events-auto print:hidden'
    >
      <ProxyMascot small className='w-28 min-w-0 sm:w-36' />
    </div>
  );
}
