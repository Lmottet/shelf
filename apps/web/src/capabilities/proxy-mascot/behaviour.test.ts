import { describe, expect, it } from 'vitest';

import { createBehaviour } from './behaviour';
import { partsOf, REST, type Pose } from './pose';

const AHEAD = { x: 0, y: 0 };
const FRAME = 1 / 60;

/** Repeatable numbers from 0 to 1 (a linear congruential generator). */
function seeded(seed: number) {
  let state = seed;
  return () => {
    state = (state * 1_103_515_245 + 12_345) % 2 ** 31;
    return state / 2 ** 31;
  };
}

/** Every pose of the next `seconds`, frame by frame. */
function watch(behaviour: ReturnType<typeof createBehaviour>, seconds: number, target = AHEAD): Pose[] {
  return Array.from({ length: Math.round(seconds / FRAME) }, () => behaviour.step(FRAME, target));
}

/** How low the upper lid's two handles are, together. */
function lidHeight(pose: Partial<Pose>) {
  const [, first = '', second = ''] = /C[\d.]+ ([\d.]+) [\d.]+ ([\d.]+)/.exec(partsOf({ ...REST, ...pose }).leftUpperLid.d) ?? [];
  return Number(first) + Number(second);
}

const most = (poses: readonly Pose[], part: keyof Pose) => Math.max(...poses.map((pose) => Math.abs(pose[part])));

describe('what Proxy does with his time', () => {
  it('does everything he does by himself within two minutes', () => {
    const poses = watch(createBehaviour(seeded(1)), 120);

    expect(most(poses, 'breath')).toBeGreaterThan(0.99);
    expect(most(poses, 'blink')).toBeGreaterThan(0.95);
    expect(most(poses, 'yawn')).toBeGreaterThan(0.99);
    expect(most(poses, 'tip')).toBeGreaterThan(10);
    expect(Math.max(most(poses, 'earLeft'), most(poses, 'earRight'))).toBeGreaterThan(8);
    // He lifts his head only for someone.
    expect(most(poses, 'lift')).toBe(0);
  });

  it('yawns for the first time after about three quarters of a minute', () => {
    const behaviour = createBehaviour(seeded(8));

    expect(most(watch(behaviour, 47), 'yawn')).toBe(0);
    expect(most(watch(behaviour, 4), 'yawn')).toBeGreaterThan(0.5);
  });

  it('never jumps from one frame to the next', () => {
    const behaviour = createBehaviour(seeded(2));
    const poses = [...watch(behaviour, 120)];
    behaviour.start('yawn');
    poses.push(...watch(behaviour, 10));

    const steps = (part: keyof Pose) => poses.slice(1).map((pose, index) => Math.abs(pose[part] - (poses[index]?.[part] ?? 0)));
    for (const part of ['breath', 'blink', 'lift', 'wide', 'yawn'] as const) expect(Math.max(...steps(part)), part).toBeLessThan(0.1);
    for (const part of ['tail', 'tip', 'earLeft', 'earRight'] as const) expect(Math.max(...steps(part)), part).toBeLessThan(6);
  });

  it('blinks slowly: closing and opening takes nearly two seconds', () => {
    const behaviour = createBehaviour(seeded(3));
    behaviour.start('blink');

    const closing = watch(behaviour, 1.95).filter((pose) => pose.blink > 0);

    expect(closing.length * FRAME).toBeGreaterThan(1.7);
  });

  it('opens his eyes and lifts his head when greeted, even in the middle of a blink', () => {
    const behaviour = createBehaviour(seeded(4));
    behaviour.start('blink');
    expect(watch(behaviour, 0.7).at(-1)?.blink).toBeGreaterThan(0.9);

    behaviour.start('greet');

    expect(watch(behaviour, 0.5).at(-1)).toMatchObject({ blink: 0, lift: 1, wide: 1 });
    expect(watch(behaviour, 3).at(-1)).toMatchObject({ lift: 0, wide: 0 });
  });

  it('looks towards a target gradually, then ahead again', () => {
    const behaviour = createBehaviour(seeded(5));

    const [first] = watch(behaviour, FRAME, { x: 1, y: -1 });
    expect(first?.lookX).toBeLessThan(0.2);
    expect(watch(behaviour, 2, { x: 1, y: -1 }).at(-1)?.lookY).toBeCloseTo(-1, 3);
    expect(watch(behaviour, 2).at(-1)?.lookX).toBeCloseTo(0, 3);
  });
});

describe('the drawing of a pose', () => {
  it('is made of numbers, whatever he does', () => {
    const poses = watch(createBehaviour(seeded(6)), 60, { x: -1, y: 1 });
    expect(most(poses, 'yawn')).toBeGreaterThan(0.99);
    for (const pose of poses) expect(JSON.stringify(partsOf(pose))).not.toMatch(/NaN|Infinity|null|undefined/);
  });

  // A prototype changed the outline of his eyes a little at each frame, until they melted.
  it('is the same at rest after moving for a while', () => {
    const before = partsOf(REST);
    const poses = watch(createBehaviour(seeded(7)), 20);
    for (const pose of poses) partsOf(pose);
    expect(partsOf(REST)).toEqual(before);
  });

  it('closes the lids on one line, and opens them wider than at rest when he is surprised', () => {
    expect(lidHeight({ blink: 1 })).toBeGreaterThan(lidHeight({}));
    expect(lidHeight({ wide: 1 })).toBeLessThan(lidHeight({}));
  });

  it('shows no teeth while his mouth is closed', () => {
    expect(partsOf(REST).upperFangs.transform).toContain('scale(1 0)');
    expect(partsOf({ ...REST, yawn: 1 }).upperFangs.transform).toContain('scale(1 1)');
  });
});
