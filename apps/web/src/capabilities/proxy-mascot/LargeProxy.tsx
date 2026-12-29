import { useStandsAlone } from './large-on-page';
import { ProxyMascot } from './ProxyMascot';

interface LargeProxyProps {
  /** The page has more to say than usual: he takes less of the screen. */
  isCrowded?: boolean;
}

/**
 * Proxy large, over sign-in and a wrong address. His size follows the screen's height, about 21rem
 * of it being left for the rest, so that he does not push the page's action off; on a very short
 * screen he is not shown, and sooner when the page is crowded.
 */
export function LargeProxy({ isCrowded = false }: Readonly<LargeProxyProps>) {
  useStandsAlone();
  return (
    <div
      data-spot='large'
      className={`flex justify-center print:hidden ${isCrowded ? '[@media(max-height:35.5rem)]:hidden' : '[@media(max-height:30rem)]:hidden'}`}
    >
      <ProxyMascot className={isCrowded ? 'w-[min(17rem,78vw,max(7rem,(100svh-27rem)*0.8))]' : 'w-[min(17rem,78vw,max(7rem,(100svh-21rem)*0.8))]'} />
    </div>
  );
}
