import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/** Where the fake context's sounds were started, in its own seconds. */
let started: number[] = [];
let contexts: FakeContext[] = [];

class FakeParam {
  value = 0;
  setValueAtTime() {
    return this;
  }
  setTargetAtTime() {
    return this;
  }
}

class FakeNode {
  connect<T>(next: T): T {
    return next;
  }
}

class FakeSource extends FakeNode {
  buffer: unknown = null;
  type = "";
  frequency = new FakeParam();
  start(at: number) {
    started.push(at);
  }
  stop() {}
}

class FakeContext {
  state: "running" | "suspended" = "suspended";
  currentTime = 10;
  sampleRate = 48000;
  destination = new FakeNode();
  constructor() {
    contexts.push(this);
  }
  async resume() {
    this.state = "running";
  }
  async suspend() {
    this.state = "suspended";
  }
  createGain() {
    return Object.assign(new FakeNode(), { gain: new FakeParam() });
  }
  createBiquadFilter() {
    return Object.assign(new FakeNode(), { type: "", frequency: new FakeParam(), Q: new FakeParam() });
  }
  createBufferSource() {
    return new FakeSource();
  }
  createOscillator() {
    return new FakeSource();
  }
  createBuffer(_channels: number, length: number) {
    const samples = new Float32Array(length);
    return { getChannelData: () => samples };
  }
}

/** A fresh copy of the module, so each test starts without an audio context. */
async function sound() {
  vi.resetModules();
  return import("./sound");
}

/** The distinct moments sounds started at (starts within 2 ms of each other are one). */
function moments(): number[] {
  const sorted = [...started].sort((a, b) => a - b);
  return sorted.filter((at, i) => i === 0 || at - sorted[i - 1]! > 0.002);
}

describe("play", () => {
  beforeEach(() => {
    started = [];
    contexts = [];
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("does nothing where there's no Web Audio", async () => {
    const { LOCK_MS, play } = await sound();
    await expect(play("lock", LOCK_MS)).resolves.toBeUndefined();
  });

  it("strikes when the cylinder locks, then again as the bolt drops", async () => {
    vi.stubGlobal("AudioContext", FakeContext);
    const { BOLT_DELAY, LOCK_MS, play } = await sound();

    await play("lock", LOCK_MS);

    const [lock, bolt, ...more] = moments();
    expect(lock).toBeCloseTo(10 + LOCK_MS / 1000, 2);
    expect(bolt! - lock!).toBeCloseTo(BOLT_DELAY, 5);
    expect(more).toEqual([]);
  });

  it("ticks and fires the hammer at once, each with a single strike", async () => {
    vi.stubGlobal("AudioContext", FakeContext);
    const { play } = await sound();

    await play("tick");
    expect(moments()).toHaveLength(1);
    expect(moments()[0]).toBeCloseTo(10, 2);
    started = [];
    await play("hammer");
    expect(moments()).toHaveLength(1);
    expect(moments()[0]).toBeCloseTo(10, 2);
  });

  it("lets the audio rest once the sound has rung", async () => {
    vi.stubGlobal("AudioContext", FakeContext);
    const { play } = await sound();

    // The click starts at 100 ms and rings for 300.
    await play("lock", 100);
    expect(contexts[0]?.state).toBe("running");
    await vi.advanceTimersByTimeAsync(350);
    expect(contexts[0]?.state).toBe("running");
    await vi.advanceTimersByTimeAsync(100);
    expect(contexts[0]?.state).toBe("suspended");
  });

  it("plays a run of cues on one clock", async () => {
    vi.stubGlobal("AudioContext", FakeContext);
    const { playAll } = await sound();

    await playAll([
      { sound: "tick", delayMs: 0 },
      { sound: "tick", delayMs: 40 },
      { sound: "reload", delayMs: 100 },
    ]);

    const [first, second, reload] = moments();
    expect(first).toBeCloseTo(10, 2);
    expect(second).toBeCloseTo(10.04, 2);
    expect(reload).toBeCloseTo(10.1, 2);
  });

  it("doesn't rest before a sound still to come", async () => {
    vi.stubGlobal("AudioContext", FakeContext);
    const { play, playAll } = await sound();

    await playAll([{ sound: "reload", delayMs: 1000 }]);
    await play("tick");
    // The tick alone would rest at 300 ms; the reload rings until 1300.
    await vi.advanceTimersByTimeAsync(600);
    expect(contexts[0]?.state).toBe("running");
    await vi.advanceTimersByTimeAsync(800);
    expect(contexts[0]?.state).toBe("suspended");
  });

  it("keeps one context and keeps it running for a sound that follows soon", async () => {
    vi.stubGlobal("AudioContext", FakeContext);
    const { play } = await sound();

    await play("tick");
    await vi.advanceTimersByTimeAsync(200);
    await play("tick");
    // Past the first tick's rest (300 ms), not yet the second's (500).
    await vi.advanceTimersByTimeAsync(200);
    expect(contexts).toHaveLength(1);
    expect(contexts[0]?.state).toBe("running");
    await vi.advanceTimersByTimeAsync(150);
    expect(contexts[0]?.state).toBe("suspended");
  });
});
