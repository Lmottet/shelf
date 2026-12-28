import { useId, type RefCallback } from 'react';

import { cn } from '@/utils/cn';

import { bringToLife } from './movement';
import * as outlines from './outlines';
import { partsOf, REST, type Part } from './pose';

/**
 * His own colours, the same by day and by lamplight: a picture's, like a cover's, so they are not
 * tokens. What he sits on and the lamp behind him follow the theme.
 */
const COLOUR = {
  ink: '#0f0d0c',
  fur: '#2a2c2e',
  shade: '#1d1d20',
  chinShadow: '#1b1b1d',
  hindPaw: '#26282a',
  tuft: '#fbfaf6',
  nose: '#6a474d',
  iris: '#e3e2a6',
  irisShade: '#a9ab80',
  glint: '#fffdf6',
  mouth: '#3b1518',
  gums: '#74343a',
  tongue: '#c4666b',
  tongueLine: '#a04b52',
  teeth: '#fbf7ec',
  castShadow: '#160d08',
  tailLight: '#a5682f',
} as const;

/** The lamp on the edge of his fur, from the outside in: each line is thinner and warmer. */
const LAMPLIGHT = [
  ['#4d3527', 29],
  ['#7a4d2b', 24],
  ['#a5682f', 19],
  ['#c4873f', 12.5],
] as const;
const COPPER = [
  ['0', '#c97349'],
  ['.55', '#a85d41'],
  ['1', '#85493a'],
] as const;

const RESTING = partsOf(REST);
/** A part that moves: drawn at rest, and found by its name to be moved. */
const part = <Name extends Part>(name: Name) => ({ 'data-part': name, ...RESTING[name] });

type Side = 'left' | 'right';
interface Pen {
  /** An id of this drawing alone: several can be on one page. */
  id: (name: string) => string;
  ink: { stroke: string; strokeWidth: number; strokeLinejoin: 'round'; strokeLinecap: 'round' };
  small: boolean;
}

/** React calls what `bringToLife` answers when he leaves the page. */
const alive: RefCallback<HTMLElement> = (host) => (host ? bringToLife(host) : undefined);

interface ProxyMascotProps {
  /** Under about 150 px wide: thicker lines and fewer whiskers, so that he stays clear. */
  small?: boolean;
  /** His width, and where he sits. */
  className?: string;
}

/**
 * Proxy, the mascot: a black cat on a shelf, with a lamp behind him. He breathes, blinks slowly,
 * looks at the pointer, and lifts his head when clicked. Decoration only: he says nothing, so
 * assistive technology skips him, and nothing may depend on him. (Bare `Proxy` is a JavaScript
 * global, hence the longer name.)
 */
export function ProxyMascot({ small = false, className }: Readonly<ProxyMascotProps>) {
  const ownId = useId();
  const pen: Pen = {
    id: (name) => `${ownId}${name}`,
    ink: { stroke: COLOUR.ink, strokeWidth: small ? 8 : 6.4, strokeLinejoin: 'round', strokeLinecap: 'round' },
    small,
  };
  return (
    <div
      ref={alive}
      aria-hidden
      data-slot='proxy-mascot'
      className={cn(
        'relative isolate motion-safe:cursor-pointer',
        '[--lamp-edge:rgb(224_168_104/0.16)] [--lamp:rgb(224_168_104/0.5)] [--shelf-top:#94704f]',
        'dark:[--lamp-edge:rgb(176_112_74/0.3)] dark:[--lamp:rgb(230_166_104/0.78)] dark:[--shelf-top:#7d5c44]',
        "before:pointer-events-none before:absolute before:-inset-x-[14%] before:-top-[8%] before:bottom-[8%] before:-z-10 before:content-['']",
        'before:bg-[radial-gradient(closest-side,var(--lamp),var(--lamp-edge)_60%,transparent)]',
        className,
      )}
    >
      <svg viewBox='150 66 730 912' focusable='false' className='block w-full overflow-visible will-change-transform'>
        <Shelf {...pen} />
        <Tail {...pen} />
        <Body {...pen} />
        <Head {...pen} />
      </svg>
    </div>
  );
}

function Light({ d, width = 1 }: Readonly<{ d: string; width?: number }>) {
  return (
    <g fill='none' strokeLinecap='round'>
      {LAMPLIGHT.map(([colour, lineWidth]) => (
        <path key={colour} d={d} stroke={colour} strokeWidth={lineWidth * width} />
      ))}
    </g>
  );
}

function Shelf({ id }: Readonly<Pen>) {
  return (
    <g>
      <linearGradient id={id('wood')} x1='0' x2='0' y1='0' y2='1'>
        <stop stopColor='var(--shelf)' />
        <stop offset='1' stopColor='var(--shelf-edge)' />
      </linearGradient>
      <clipPath id={id('shelf-top')}>
        <path d='M192 776H838L870 846H160Z' />
      </clipPath>
      <clipPath id={id('shelf-face')}>
        <path d='M160 846H870V888H160Z' />
      </clipPath>
      <path d='M192 776H838L870 847H160Z' fill='var(--shelf-top)' />
      <path d='M160 845H870V880Q870 888 862 888H168Q160 888 160 880Z' fill={`url(#${id('wood')})`} />
      <path d='M160 846.5H870' stroke='#fff' strokeOpacity='.16' strokeWidth='3' />
      {/* The shadows he casts: under him and his paws, then the tail's on the top and on the face. */}
      <g clipPath={`url(#${id('shelf-top')})`} fill={COLOUR.castShadow} opacity='.42'>
        <ellipse cx='520' cy='806' rx='200' ry='20' />
        <ellipse cx='460' cy='832' rx='47' ry='6' />
        <ellipse cx='575' cy='832' rx='47' ry='6' />
        <path d={outlines.LYING_TAIL} fill='none' stroke={COLOUR.castShadow} strokeWidth='58' transform='translate(7 11)' />
      </g>
      <g clipPath={`url(#${id('shelf-face')})`}>
        <path
          {...part('tail')}
          fill='none'
          stroke={COLOUR.castShadow}
          strokeOpacity='.45'
          strokeWidth='60'
          strokeLinecap='round'
          transform='translate(15 7)'
        />
      </g>
    </g>
  );
}

function Tail({ small }: Readonly<Pen>) {
  return (
    <g fill='none' strokeLinecap='round' strokeLinejoin='round'>
      <path {...part('tail')} stroke={COLOUR.ink} strokeWidth={small ? 67 : 64} />
      <path {...part('tail')} stroke={COLOUR.tailLight} strokeWidth='51' />
      <path {...part('tail')} stroke={COLOUR.shade} strokeWidth='47' transform='translate(3 -.5)' />
      <path {...part('tail')} stroke={COLOUR.fur} strokeWidth='35' transform='translate(7 -6)' />
    </g>
  );
}

function Haunch({ side, id, ink }: Readonly<Pen & { side: Side }>) {
  const clip = id(`haunch-${side}`);
  return (
    <>
      <clipPath id={clip}>
        <path d={outlines.HAUNCH_FILL[side]} />
      </clipPath>
      <path d={outlines.HAUNCH_FILL[side]} fill={COLOUR.fur} />
      <g clipPath={`url(#${clip})`}>
        <path d={outlines.HAUNCH_SHADE[side]} fill={COLOUR.shade} />
        <Light d={outlines.LIGHT.haunch[side]} width={side === 'left' ? 0.95 : 1} />
      </g>
      <path d={outlines.HAUNCH[side]} fill='none' {...ink} />
    </>
  );
}

function Body(pen: Readonly<Pen>) {
  const { id, ink } = pen;
  return (
    <>
      <g {...part('trunk')}>
        <clipPath id={id('back')}>
          <path d={outlines.BACK} />
        </clipPath>
        <path d={outlines.BACK} fill={COLOUR.fur} {...ink} />
        <g clipPath={`url(#${id('back')})`}>
          <Light d={outlines.LIGHT.back.left} width={0.8} />
          <Light d={outlines.LIGHT.back.right} />
        </g>
        <path d={outlines.BACK_EDGES} fill='none' {...ink} />
      </g>
      <Haunch side='left' {...pen} />
      <Haunch side='right' {...pen} />
      <g fill={COLOUR.castShadow} opacity='.5'>
        <ellipse cx='386' cy='804' rx='47' ry='7' />
        <ellipse cx='645' cy='803' rx='47' ry='7' />
      </g>
      <path d={outlines.HIND_PAW.left} fill={COLOUR.hindPaw} {...ink} />
      <path d={outlines.HIND_PAW.right} fill={COLOUR.hindPaw} {...ink} />
      <path d={outlines.HIND_TOES} fill='none' {...ink} />
      <g {...part('chest')}>
        <clipPath id={id('torso')}>
          <path d={outlines.TORSO} />
        </clipPath>
        <path d={outlines.TORSO} fill={COLOUR.fur} {...ink} />
        <g clipPath={`url(#${id('torso')})`}>
          <path d={outlines.BELLY} fill={COLOUR.shade} />
          <path {...part('chinShadow')} d={outlines.CHIN_SHADOW} fill={COLOUR.chinShadow} />
          <Light d={outlines.LIGHT.chest.left} width={0.95} />
          <Light d={outlines.LIGHT.chest.right} width={0.9} />
        </g>
        <path d={outlines.TORSO} fill='none' {...ink} />
        <path d={outlines.INNER_LEGS} fill='none' {...ink} />
        <path d={outlines.FRONT_TOES} fill='none' {...ink} />
        <path d={outlines.TUFT} fill={COLOUR.tuft} />
      </g>
    </>
  );
}

function Head(pen: Readonly<Pen>) {
  const { id, ink } = pen;
  return (
    <g {...part('head')}>
      <clipPath id={id('skull')}>
        <path {...part('skull')} />
      </clipPath>
      {/* The ears are outlined behind the skull and filled in front of it: no line where they meet. */}
      <g {...part('earLeft')}>
        <path d={outlines.EAR.left} fill={COLOUR.fur} {...ink} />
      </g>
      <g {...part('earRight')}>
        <path d={outlines.EAR.right} fill={COLOUR.fur} {...ink} />
      </g>
      <path {...part('skull')} fill={COLOUR.fur} {...ink} />
      <g {...part('earLeft')}>
        <Ear side='left' {...pen} />
      </g>
      <g {...part('earRight')}>
        <Ear side='right' {...pen} />
      </g>
      <g clipPath={`url(#${id('skull')})`}>
        <Light d={outlines.LIGHT.crown} width={0.85} />
        <Light d={outlines.LIGHT.cheek} />
      </g>
      <path d={outlines.SKULL_EDGES} fill='none' {...ink} />
      <path {...part('jaw')} fill='none' {...ink} />
      <g {...part('eyes')}>
        <Eye side='left' {...pen} />
        <Eye side='right' {...pen} />
      </g>
      <Mouth {...pen} />
      <Whiskers {...pen} />
    </g>
  );
}

function Ear({ side, id }: Readonly<Pen & { side: Side }>) {
  const [clip, copper] = [id(`ear-${side}`), id(`copper-${side}`)];
  return (
    <>
      <clipPath id={clip}>
        <path d={outlines.EAR[side]} />
      </clipPath>
      <linearGradient id={copper} x1={side === 'left' ? '0' : '1'} x2={side === 'left' ? '1' : '0'} y1='.6' y2='.2'>
        {COPPER.map(([offset, colour]) => (
          <stop key={offset} offset={offset} stopColor={colour} />
        ))}
      </linearGradient>
      <path d={outlines.EAR[side]} fill={COLOUR.fur} />
      <g clipPath={`url(#${clip})`}>
        <Light d={outlines.LIGHT.ear[side]} width={0.55} />
      </g>
      <path d={outlines.INNER_EAR[side]} fill={`url(#${copper})`} stroke={COLOUR.ink} strokeWidth='4.5' strokeLinejoin='round' />
      <path d={outlines.EAR_HAIR[side]} fill='none' stroke={COLOUR.ink} strokeWidth='2.6' strokeLinecap='round' />
    </>
  );
}

function Eye({ side, id, ink, small }: Readonly<Pen & { side: Side }>) {
  const clip = id(`eye-${side}`);
  const left = side === 'left' ? 401.5 : 533;
  return (
    <>
      <clipPath id={clip}>
        <path {...part(`${side}Eye`)} />
      </clipPath>
      <g clipPath={`url(#${clip})`}>
        <rect x={left} y='262' width='90' height='72' fill={COLOUR.iris} />
        <path d={`M${left} 262h90v29q-45 -10 -90 0z`} fill={COLOUR.irisShade} opacity='.75' />
        <ellipse {...part(`${side}Pupil`)} fill={COLOUR.ink} />
        <ellipse {...part(`${side}Glint`)} rx='6.48' ry='8.4' fill={COLOUR.glint} />
      </g>
      <path {...part(`${side}LowerLid`)} fill='none' {...ink} />
      <path {...part(`${side}UpperLid`)} fill='none' {...ink} strokeWidth={small ? 9 : 7.4} />
    </>
  );
}

function Mouth({ id, ink }: Readonly<Pen>) {
  return (
    <>
      <clipPath id={id('mouth')}>
        <path {...part('mouth')} />
      </clipPath>
      <g clipPath={`url(#${id('mouth')})`}>
        <path {...part('mouth')} fill={COLOUR.mouth} stroke={COLOUR.gums} strokeWidth='15' />
        {/* Drawn for a wider yawn than the one he has. */}
        <g transform='translate(516 388) scale(.84 .76) translate(-516 -388)'>
          <g {...part('tongue')}>
            <path d={outlines.TONGUE} fill={COLOUR.tongue} />
            <path d='M516 424V476' fill='none' stroke={COLOUR.tongueLine} strokeWidth='4' strokeLinecap='round' />
          </g>
          <path {...part('lowerFangs')} d={outlines.LOWER_FANGS} fill={COLOUR.teeth} />
          <path {...part('upperFangs')} d={outlines.UPPER_FANGS} fill={COLOUR.teeth} />
        </g>
      </g>
      <g {...part('nose')}>
        <path d={outlines.NOSE} fill={COLOUR.nose} />
        <path d={outlines.NOSTRILS} fill={COLOUR.ink} />
        <path d={outlines.NOSE_EDGES} fill='none' {...ink} />
      </g>
      <path {...part('lip')} fill='none' {...ink} />
      <path {...part('mouth')} fill='none' {...ink} />
    </>
  );
}

function Whiskers({ small }: Readonly<Pen>) {
  const shown = (whiskers: readonly string[]) => (small ? whiskers.filter((_, index) => index !== 1) : whiskers).join('');
  return (
    <g fill='none' stroke={COLOUR.ink} strokeWidth={small ? 6 : 3.1} strokeLinecap='round'>
      <path {...part('whiskersLeft')} d={shown(outlines.WHISKERS.left)} />
      <path {...part('whiskersRight')} d={shown(outlines.WHISKERS.right)} />
      <g {...part('eyes')}>{small ? null : <path d={outlines.BROWS} strokeWidth='2.8' />}</g>
    </g>
  );
}
