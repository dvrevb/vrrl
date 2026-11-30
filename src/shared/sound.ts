// The wheel's clicks, made with Web Audio rather than sound files. Each is
// one or two metal strikes: a burst of bright noise with a short ring of
// two partials that aren't harmonics of each other, so it reads as steel,
// all above 1.2 kHz so laptop speakers play it. The audio context runs only
// around a sound, so a hidden wheel keeps no audio stream open.

/** What the wheel can sound like. */
export type Sound =
  /** The wheel's cylinder locking into place as it opens. */
  | "lock"
  /** A sub-wheel locking in: smaller, so softer and higher. */
  | "subLock"
  /** A cylinder turning by one chamber: a light ratchet tick. */
  | "tick"
  /** An item chosen: the hammer falling, lower and firmer. */
  | "hammer";

/** When the root cylinder locks, from the start of its spin-in: the overshoot at 75% of 260 ms (Cylinder.svelte). */
export const LOCK_MS = 195;
/** When a sub-wheel locks: 75% of its 200 ms spin-in. */
export const SUB_LOCK_MS = 150;
/** When the reduced-motion fade ends (Cylinder.svelte). */
export const FADE_MS = 120;
/** The bolt drops this long after the cylinder comes round, in seconds. */
export const BOLT_DELAY = 0.028;
/** How long the context keeps running after a sound starts, before it's suspended. */
const RING_MS = 300;

/** One strike: when (seconds after the sound starts), how loud (0–1), how bright, how long it rings. */
interface Strike {
  after: number;
  level: number;
  /** Noise below this is cut, in Hz. */
  brightness: number;
  partials: readonly number[];
  /** Time constants of the noise's and the ring's fall, in seconds. */
  snap: number;
  ring: number;
}

const STRIKES: Record<Sound, readonly Strike[]> = {
  // The cylinder coming round, then the bolt dropping into its notch.
  lock: [
    { after: 0, level: 1, brightness: 1800, partials: [2350, 3800], snap: 0.006, ring: 0.015 },
    { after: BOLT_DELAY, level: 0.7, brightness: 1800, partials: [2350, 3800], snap: 0.006, ring: 0.015 },
  ],
  subLock: [
    { after: 0, level: 0.6, brightness: 2400, partials: [2950, 4750], snap: 0.005, ring: 0.012 },
    { after: 0.022, level: 0.42, brightness: 2400, partials: [2950, 4750], snap: 0.005, ring: 0.012 },
  ],
  tick: [{ after: 0, level: 0.35, brightness: 3000, partials: [3400, 5300], snap: 0.003, ring: 0.006 }],
  hammer: [{ after: 0, level: 1, brightness: 1200, partials: [1650, 2700], snap: 0.008, ring: 0.02 }],
};

let context: AudioContext | null = null;
let noise: AudioBuffer | null = null;
let quiet: ReturnType<typeof setTimeout> | undefined;

/** Play `sound` `delayMs` from now. Does nothing where there's no Web Audio. */
export async function play(sound: Sound, delayMs = 0): Promise<void> {
  const asked = performance.now();
  if (typeof AudioContext === "undefined") return;
  let ctx: AudioContext;
  try {
    context ??= new AudioContext();
    ctx = context;
    await ctx.resume();
  } catch {
    return;
  }
  const wait = Math.max(0, delayMs - (performance.now() - asked));
  const at = ctx.currentTime + wait / 1000;
  const out = ctx.createGain();
  out.gain.value = 0.6;
  out.connect(ctx.destination);
  for (const strike of STRIKES[sound]) hit(ctx, out, at + strike.after, strike);
  clearTimeout(quiet);
  quiet = setTimeout(() => void ctx.suspend(), wait + RING_MS);
}

function hit(ctx: AudioContext, out: AudioNode, at: number, strike: Strike): void {
  noise ??= noiseBuffer(ctx);
  const burst = ctx.createBufferSource();
  burst.buffer = noise;
  const bright = ctx.createBiquadFilter();
  bright.type = "highpass";
  bright.frequency.value = strike.brightness;
  const snap = ctx.createGain();
  snap.gain.setValueAtTime(strike.level, at);
  snap.gain.setTargetAtTime(0, at, strike.snap);
  burst.connect(bright).connect(snap).connect(out);
  burst.start(at);
  burst.stop(at + 0.05);

  for (const frequency of strike.partials) {
    const tone = ctx.createOscillator();
    tone.type = "sine";
    tone.frequency.setValueAtTime(frequency, at);
    const ring = ctx.createGain();
    ring.gain.setValueAtTime(strike.level * 0.25, at);
    ring.gain.setTargetAtTime(0, at, strike.ring);
    tone.connect(ring).connect(out);
    tone.start(at);
    tone.stop(at + strike.ring * 8);
  }
}

function noiseBuffer(ctx: AudioContext): AudioBuffer {
  const buffer = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * 0.05), ctx.sampleRate);
  const samples = buffer.getChannelData(0);
  for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1;
  return buffer;
}
