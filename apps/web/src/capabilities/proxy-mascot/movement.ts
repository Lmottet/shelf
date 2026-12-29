import { createBehaviour } from './behaviour';
import { partsOf, REST, type Part, type Pose } from './pose';

/** How far the pointer is when he looks as far as he can, in pixels. */
const FAR = 220;
/** Seconds without a move of the pointer after which he looks ahead again. */
const LOSES_INTEREST = 5;
/** The longest step between two frames, in seconds: after a pause he carries on, he does not jump. */
const LONGEST_STEP = 0.05;

/**
 * Moves the drawing in `host`, frame by frame, until the function it returns is called. It writes
 * straight to the parts React drew (`data-part`), without rendering again. He keeps still for people
 * who ask their system for less motion, and nothing runs while he is out of sight.
 */
export function bringToLife(host: HTMLElement): () => void {
  const drawn = Array.from(host.querySelectorAll<SVGElement>('[data-part]'), (element) => ({ element, part: element.dataset['part'] as Part }));
  const lessMotion = matchMedia('(prefers-reduced-motion: reduce)');
  const behaviour = createBehaviour();
  const listening = new AbortController();
  let pointer: { x: number; y: number; age: number } | undefined;
  let isInSight = false;
  let frame: number | undefined;
  let lastFrameAt: number | undefined;

  function draw(pose: Pose) {
    const parts = partsOf(pose);
    for (const { element, part } of drawn) {
      const attributes = Object.entries(parts[part]);
      for (const [name, value] of attributes) element.setAttribute(name, String(value));
    }
  }

  /** From his eyes to the pointer, 1 being as far as he looks. */
  function target() {
    if (!pointer || pointer.age > LOSES_INTEREST) return { x: 0, y: 0 };
    const box = host.getBoundingClientRect();
    const x = pointer.x - (box.left + box.width / 2);
    const y = pointer.y - (box.top + box.height * 0.26);
    const distance = Math.max(FAR, Math.hypot(x, y));
    return { x: x / distance, y: y / distance };
  }

  function move(time: number) {
    const seconds = Math.min(LONGEST_STEP, (time - (lastFrameAt ?? time)) / 1000);
    lastFrameAt = time;
    if (pointer) pointer.age += seconds;
    draw(behaviour.step(seconds, target()));
    frame = requestAnimationFrame(move);
  }

  function stop() {
    if (frame !== undefined) cancelAnimationFrame(frame);
    frame = undefined;
    lastFrameAt = undefined;
  }

  function moveOrStop() {
    stop();
    if (lessMotion.matches) draw(REST);
    else if (isInSight) frame = requestAnimationFrame(move);
  }

  const sight = new IntersectionObserver((entries) => {
    isInSight = entries.at(-1)?.isIntersecting ?? false;
    moveOrStop();
  });
  sight.observe(host);

  const { signal } = listening;
  lessMotion.addEventListener('change', moveOrStop, { signal });
  globalThis.addEventListener(
    'pointermove',
    ({ clientX, clientY }) => {
      pointer = { x: clientX, y: clientY, age: 0 };
    },
    { signal, passive: true },
  );
  host.addEventListener(
    'pointerenter',
    () => {
      behaviour.start('blink');
    },
    { signal },
  );
  // He is pressed for the fun of it: focus stays where it was, in the field being typed in say.
  host.addEventListener(
    'mousedown',
    (event) => {
      event.preventDefault();
    },
    { signal },
  );
  host.addEventListener(
    'click',
    () => {
      behaviour.start('greet');
    },
    { signal },
  );

  return () => {
    listening.abort();
    sight.disconnect();
    stop();
  };
}
