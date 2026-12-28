import { LYING_TAIL } from './outlines';

/** Everything that moves, as numbers. At rest they are all 0; 1 is a whole movement unless noted. */
export interface Pose {
  /** Breathed in. A yawn goes past 1. */
  breath: number;
  /** Eyes closed. */
  blink: number;
  /** Degrees, clockwise. */
  earLeft: number;
  earRight: number;
  /** Degrees the hanging tail bends: along its length, and at the tip alone. */
  tail: number;
  tip: number;
  /** Head up. */
  lift: number;
  /** Eyes wide. */
  wide: number;
  /** Mouth open. */
  yawn: number;
  /** Where he looks, from -1 to 1: left to right, and up to down. */
  lookX: number;
  lookY: number;
}

export const REST: Readonly<Pose> = {
  breath: 0,
  blink: 0,
  earLeft: 0,
  earRight: 0,
  tail: 0,
  tip: 0,
  lift: 0,
  wide: 0,
  yawn: 0,
  lookX: 0,
  lookY: 0,
};

type Point = readonly [x: number, y: number];
/** A point of a shape that opens: where it is with the mouth closed, then in a full yawn. */
type Opening = readonly [x: number, y: number, openX: number, openY: number];

/** The lower half of the skull, cheek to cheek, as Bézier points. */
const JAW: readonly Opening[] = [
  [642, 388, 642.72, 395.2],
  [630, 399, 630.72, 411.24],
  [614, 407, 614, 426.44],
  [585, 420, 592.92, 447.36],
  [556, 433, 568.96, 475.48],
  [530, 440, 540.8, 487.52],
  [520, 442.5, 527.2, 493.26],
  [510, 442.5, 504.24, 493.26],
  [500, 440, 490.64, 487.52],
  [470, 432, 461.36, 475.2],
  [440, 424, 437.12, 448.48],
  [413, 412, 416.6, 427.84],
  [392, 401, 398.48, 411.8],
  [374, 382, 378.32, 392.08],
  [364, 364, 365.44, 371.2],
];

/** The mouth: along the upper lip, then back along the lower one, which lies on it when closed. */
const MOUTH_CORNER: Opening = [484, 405, 460.56, 409.28];
const MOUTH: readonly Opening[] = [
  [486, 409, 457.2, 392.56],
  [492, 412, 475.68, 383.44],
  [500, 411, 494.16, 386.48],
  [507, 410, 504.24, 388],
  [513, 406, 510.96, 391.04],
  [516, 400, 516, 394.84],
  [519, 406, 521.04, 391.04],
  [525, 410, 527.76, 388],
  [532, 411, 537.84, 386.48],
  [540, 412, 556.32, 383.44],
  [546, 409, 574.8, 392.56],
  [548, 405, 571.44, 409.28],
  [546, 409.5, 569.76, 432.08],
  [540, 412.5, 558, 456.4],
  [532, 411.5, 541.2, 465.52],
  [525, 410.5, 532.8, 470.08],
  [519, 406.5, 524.4, 470.84],
  [516, 400.5, 516, 470.84],
  [513, 406.5, 507.6, 470.84],
  [507, 410.5, 499.2, 470.08],
  [500, 411.5, 490.8, 465.52],
  [492, 412.5, 474, 456.4],
  [486, 409.5, 462.24, 432.08],
  MOUTH_CORNER,
];

/** The viewer's left eye, open. The lids are curves between the corners, through two handles each. */
const EYE = {
  outer: [411, 294],
  inner: [479, 316],
  upperLid: [
    [418, 262],
    [466, 256],
  ],
  lowerLid: [
    [417, 321],
    [454, 335],
  ],
  /** The ends of the lid lines, a little past the corners. */
  lash: [403, 289],
  tear: [482, 320],
  pupil: [446.5, 299],
  /** The glint, from the pupil's centre: on the same side in both eyes, since the lamp is one. */
  glint: [-8.5, -10],
} as const satisfies Record<string, Point | readonly [Point, Point]>;

/** What hangs below the shelf's front edge: from the fold to the tip, cut into short straight steps. */
const HANGING_TAIL = [...cubic([234, 868], [235, 905], [258, 940], [300, 940], 18), ...cubic([300, 940], [321, 940], [338, 936], [350, 927], 9)];

function cubic(a: Point, b: Point, c: Point, d: Point, steps: number): { dx: number; dy: number }[] {
  const at = (axis: 0 | 1, t: number) => (1 - t) ** 3 * a[axis] + 3 * (1 - t) ** 2 * t * b[axis] + 3 * (1 - t) * t ** 2 * c[axis] + t ** 3 * d[axis];
  return Array.from({ length: steps }, (_, step) => {
    const [from, to] = [step / steps, (step + 1) / steps];
    return { dx: at(0, to) - at(0, from), dy: at(1, to) - at(1, from) };
  });
}

const mix = (from: number, to: number, share: number) => from + (to - from) * share;
const mixPoint = (from: Point, to: Point, shareX: number, shareY = shareX): Point => [mix(from[0], to[0], shareX), mix(from[1], to[1], shareY)];
const write = ([x, y]: Point) => `${x.toFixed(2)} ${y.toFixed(2)}`;
const opened = ([x, y, openX, openY]: Opening, share: number): Point => [mix(x, openX, share), mix(y, openY, share)];
const curve = (points: readonly Opening[], share: number) => `C${points.map((point) => write(opened(point, share))).join(' ')}`;

/** Each step turns a little more than the one before, so the tail bends and never kinks. */
function tailPath({ tail, tip }: Pose): string {
  let [x, y] = [234, 868];
  const points = HANGING_TAIL.map(({ dx, dy }, index) => {
    const along = (index + 1) / HANGING_TAIL.length;
    const angle = ((tail * 1.5 * along + tip * 1.7 * along ** 2) * Math.PI) / 180;
    x += dx * Math.cos(angle) - dy * Math.sin(angle);
    y += dx * Math.sin(angle) + dy * Math.cos(angle);
    return write([x, y]);
  });
  return `${LYING_TAIL}L${points.join('L')}`;
}

/** Both lids close on a line near the lower one, and the eye levels out: sleepy, never a glare. */
function eye({ blink, wide, lookX, lookY }: Pose, side: 'left' | 'right') {
  const place = ([x, y]: Point): Point => [side === 'left' ? x : 1024.5 - x, y];
  const level = (EYE.outer[1] + EYE.inner[1]) / 2 + 1;
  const levelling = Math.min(1, blink * 1.5);
  const levelled = ([x, y]: Point, offset = 0) => write(place([x, mix(y, level + offset, levelling)]));
  const handle = (index: 0 | 1) => {
    const [upper, lower] = [EYE.upperLid[index], EYE.lowerLid[index]];
    const closed = mixPoint(upper, lower, 0.7, 0.93);
    return {
      upper: write(place(mixPoint([upper[0], upper[1] - 3 * wide], closed, blink, blink ** 1.35))),
      lower: write(place(mixPoint(lower, closed, blink))),
    };
  };
  const [outer, inner] = [levelled(EYE.outer), levelled(EYE.inner)];
  const [first, second] = [handle(0), handle(1)];
  const upperLid = `C${first.upper} ${second.upper} ${inner}`;
  const [pupilX, pupilY] = place(EYE.pupil);
  return {
    opening: { d: `M${outer}${upperLid}C${second.lower} ${first.lower} ${outer}Z` },
    upperLid: { d: `M${levelled(EYE.lash, -3)}L${outer}${upperLid}` },
    lowerLid: { d: `M${outer}C${first.lower} ${second.lower} ${inner}L${levelled(EYE.tear, 1)}` },
    pupil: { cx: pupilX + lookX * 10, cy: pupilY + lookY * 5, rx: mix(12.5, 18.5, wide), ry: mix(18, 20.5, wide) },
    glint: { cx: pupilX + EYE.glint[0] + lookX * 5, cy: pupilY + EYE.glint[1] + lookY * 2 },
  };
}

/** The SVG attributes of every part that moves, in a pose. */
export function partsOf(pose: Pose) {
  const { breath, lift, yawn, lookX, lookY } = pose;
  const headY = -4.6 * breath - 11 * lift - 11 * yawn + lookY * 2 * (1 - yawn);
  const jaw = curve(JAW, yawn);
  // Teeth grow out of the lips as the mouth opens: a cat's do not show before.
  const teeth = Math.min(1, 1.25 * yawn);
  const breathing = (wider: number) => ({
    transform: `translate(515 834) scale(${1 + wider * breath} ${1 + 0.011 * breath}) translate(-515 -834)`,
  });
  const [leftEye, rightEye] = [eye(pose, 'left'), eye(pose, 'right')];

  return {
    tail: { d: tailPath(pose) },
    trunk: breathing(0.008),
    chest: breathing(0.004),
    head: { transform: `translate(${lookX * 3} ${headY}) rotate(${lookX * 1.6 - 2.2 * lift - 2.5 * yawn} 515 420)` },
    chinShadow: { transform: `translate(${lookX * 2} ${headY * 0.6 + 38 * yawn})` },
    earLeft: { transform: `rotate(${pose.earLeft - 3 * lift - 11 * yawn} 446 186)` },
    earRight: { transform: `rotate(${pose.earRight + 3 * lift + 11 * yawn} 577 186)` },
    skull: {
      d: `M458 168Q512 152 563 168C612 180 646 218 660 262C668 278 672 292 672 308C671 332 664 352 652 372${jaw}C354 345 349 328 349 309C349 290 354 278 360 264C374 218 408 180 458 168Z`,
    },
    jaw: { d: `M652 372${jaw}` },
    eyes: { transform: `translate(0 ${-6 * yawn})` },
    leftEye: leftEye.opening,
    leftUpperLid: leftEye.upperLid,
    leftLowerLid: leftEye.lowerLid,
    leftPupil: leftEye.pupil,
    leftGlint: leftEye.glint,
    rightEye: rightEye.opening,
    rightUpperLid: rightEye.upperLid,
    rightLowerLid: rightEye.lowerLid,
    rightPupil: rightEye.pupil,
    rightGlint: rightEye.glint,
    nose: { transform: `translate(0 ${-9 * yawn})` },
    lip: { d: `M516 ${389 - 9 * yawn}V${mix(400, 395, yawn)}` },
    mouth: { d: `M${write(opened(MOUTH_CORNER, yawn))}${curve(MOUTH, yawn)}Z` },
    tongue: { transform: `translate(0 ${-84 * (1 - yawn)})` },
    upperFangs: { transform: `translate(0 ${378 + 22 * (1 - yawn)}) scale(1 ${teeth}) translate(0 -378)` },
    lowerFangs: { transform: `translate(0 ${496 - 84 * (1 - yawn)}) scale(1 ${teeth}) translate(0 -496)` },
    whiskersLeft: { transform: `translate(0 ${-10 * yawn}) rotate(${6 * yawn} 455 383)` },
    whiskersRight: { transform: `translate(0 ${-10 * yawn}) rotate(${-6 * yawn} 577 383)` },
  };
}

export type Part = keyof ReturnType<typeof partsOf>;
