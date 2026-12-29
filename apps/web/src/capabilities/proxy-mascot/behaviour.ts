import { REST, type Pose } from './pose';

/** One thing Proxy does, once, over a few seconds. */
export type Act = 'blink' | 'ear' | 'tail' | 'yawn' | 'greet';

/** Seconds from the moment he appears to the first of each act he does by himself. */
const FIRST = { blink: 4.4, tail: 6, ear: 8, yawn: 48 };
/** Then how long until the next: at least the first number of seconds, at most both together. */
const PAUSE = { blink: [11, 11], tail: [10, 12], ear: [12, 16], yawn: [80, 80] } as const;
const BY_HIMSELF = ['blink', 'tail', 'ear', 'yawn'] as const;

const YAWN_LENGTH = 5;

/** 0 to 1 with a soft start and end; stays at 0 before and at 1 after. */
function ease(t: number): number {
  const share = Math.min(1, Math.max(0, t));
  return share * share * (3 - 2 * share);
}

/** Up over `up` seconds, held, then down over `down` seconds. */
function swell(t: number, up: number, hold: number, down: number): number {
  return t < up ? ease(t / up) : 1 - ease((t - up - hold) / down);
}

/** How open the mouth is, `t` seconds into a yawn: parted, slowly opened, stretched, then closed faster. */
function openness(t: number): number {
  if (t < 0.75) return 0.16 * ease((t - 0.25) / 0.5);
  if (t < 1.75) return 0.16 + 0.84 * ease(t - 0.75);
  if (t < 2.55) return 1 + 0.035 * Math.sin((t - 1.75) * 3.9);
  return 1 - ease((t - 2.55) / 0.62);
}

/** A yawn is also a deep breath, and closed eyes that open last. */
function yawn(pose: Pose, t: number): Pose {
  if (t >= YAWN_LENGTH) return pose;
  const deepBreath = 2.3 * (t < 2.5 ? ease((t - 0.3) / 1.6) : 1 - ease((t - 2.5) / 1.1));
  const instead = t < 4 ? ease(t / 0.5) : 1 - ease(t - 4);
  return {
    ...pose,
    yawn: openness(t),
    blink: Math.max(pose.blink, t < 2.9 ? ease((t - 0.2) / 0.85) : 1 - ease((t - 3.15) / 0.95)),
    breath: pose.breath + (deepBreath - pose.breath) * instead,
    tip: pose.tip + 16 * swell(t - 0.8, 0.9, 0.9, 0.9),
  };
}

/** The slow sway he always has, and now and then a wider sweep that reaches the tip a moment later. */
function sway(now: number, sinceSweep: number): Pick<Pose, 'tail' | 'tip'> {
  const sweep = (t: number) => Math.sin((t * 2 * Math.PI) / 2.2);
  const wide = sinceSweep < 2.2 ? 9 * sweep(sinceSweep) * ease(sinceSweep / 0.3) * (1 - ease((sinceSweep - 1.4) / 0.8)) : 0;
  const curl = sinceSweep < 2.4 ? 15 * sweep(Math.max(0, sinceSweep - 0.18)) * (1 - ease((sinceSweep - 1.6) / 0.8)) : 0;
  return { tail: 3.2 * Math.sin(now * 0.8) + wide, tip: 5 * Math.sin(now * 0.8 - 0.9) + curl };
}

/** A quick shake that dies out. */
const flick = (t: number) => (t < 0.7 ? 15 * Math.exp(-4.5 * t) * Math.sin(t * 21) : 0);

/**
 * What Proxy does with his time. It keeps its own clock, moved by `step`, so he stops when nobody
 * draws him and carries on from there. `random` gives numbers from 0 to 1.
 */
export function createBehaviour(random: () => number = Math.random) {
  let now = 0;
  let flickedEar: 'earLeft' | 'earRight' = 'earLeft';
  let look = { x: 0, y: 0 };
  const due = { ...FIRST };
  const started = new Map<Act, number>();
  const since = (act: Act) => now - (started.get(act) ?? -Infinity);

  function start(act: Act) {
    // Woken up: he looks at you, eyes open.
    if (act === 'greet') started.delete('blink');
    else if (act === 'ear') flickedEar = random() < 0.5 ? 'earLeft' : 'earRight';
    started.set(act, now);
  }

  function startWhatIsDue() {
    for (const act of BY_HIMSELF) {
      if (now <= due[act]) continue;
      const [least, more] = PAUSE[act];
      due[act] = now + least + random() * more;
      // His eyes are already closed in a yawn.
      if (act !== 'blink' || since('yawn') > YAWN_LENGTH) start(act);
    }
  }

  return {
    start,
    /** Moves his clock on by `seconds` and answers how he is then, looking towards `target`. */
    step(seconds: number, target: Readonly<{ x: number; y: number }>): Pose {
      now += seconds;
      startWhatIsDue();
      const follow = 1 - Math.exp(-7 * seconds);
      look = { x: look.x + (target.x - look.x) * follow, y: look.y + (target.y - look.y) * follow };
      const pose: Pose = {
        ...REST,
        ...sway(now, since('tail')),
        breath: 0.5 - 0.5 * Math.cos((now * 2 * Math.PI) / 4.4),
        blink: 0.97 * swell(since('blink'), 0.6, 0.45, 0.85),
        [flickedEar]: (flickedEar === 'earRight' ? 1 : -1) * flick(since('ear')),
        lift: swell(since('greet'), 0.38, 1.3, 0.9),
        wide: swell(since('greet'), 0.22, 1.5, 1),
        lookX: look.x,
        lookY: look.y,
      };
      return yawn(pose, since('yawn'));
    },
  };
}
