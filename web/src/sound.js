// The lab's sounds, made here from noise and tones, so there is nothing to download and nothing of
// anyone else's. The game says what happened and how loud (crates/critter-crash `lab::Sound`), and
// `hear` plays it. It also buzzes the phone it is played on, where the browser can.
//
// A browser lets a page make sound only once the player has touched it, so the first touch, click
// or key wakes the sound.

let audio = null, out = null, noise = null;
const last = {};

function wake() {
  if (!audio) {
    const Audio = globalThis.AudioContext ?? globalThis.webkitAudioContext;
    if (!Audio) return;
    audio = new Audio();
    // Many things break at once: the compressor keeps that loud and clean.
    out = audio.createDynamicsCompressor();
    out.threshold.value = -16;
    out.ratio.value = 6;
    // Whatever still gets through, a falling tower's first blow, is rounded off and not cut off.
    const level = audio.createGain();
    level.gain.value = 0.7;
    const round = audio.createWaveShaper();
    round.curve = Float32Array.from({ length: 1025 }, (_, i) => 0.95 * Math.tanh((i / 512 - 1) * 1.4));
    out.connect(level).connect(round).connect(audio.destination);
    noise = audio.createBuffer(1, audio.sampleRate, audio.sampleRate);
    const data = noise.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
  }
  if (audio.state !== 'running') audio.resume().catch(() => {});
}
for (const event of ['pointerdown', 'pointerup', 'touchend', 'keydown']) {
  globalThis.addEventListener?.(event, wake, { capture: true, passive: true });
}

/// A gain that starts at `loud` and has died away `length` seconds later.
function fade(loud, length, at) {
  const gain = audio.createGain();
  gain.gain.setValueAtTime(loud, at);
  gain.gain.exponentialRampToValueAtTime(0.001, at + length);
  gain.connect(out);
  return gain;
}

/// A tone sliding from `from` to `to` hertz.
function tone(from, to, length, loud, type = 'sine', wait = 0) {
  const at = audio.currentTime + wait;
  const voice = audio.createOscillator();
  voice.type = type;
  voice.frequency.setValueAtTime(from, at);
  voice.frequency.exponentialRampToValueAtTime(to, at + length);
  voice.connect(fade(loud, length, at));
  voice.start(at);
  voice.stop(at + length);
}

/// Noise through a filter sliding from `from` to `to` hertz.
function hiss(kind, from, to, length, loud, wait = 0) {
  const at = audio.currentTime + wait;
  const voice = audio.createBufferSource();
  voice.buffer = noise;
  voice.loop = true;
  const filter = audio.createBiquadFilter();
  filter.type = kind;
  filter.frequency.setValueAtTime(from, at);
  filter.frequency.exponentialRampToValueAtTime(to, at + length);
  voice.connect(filter).connect(fade(loud, length, at));
  voice.start(at, Math.random() * 0.5);
  voice.stop(at + length);
}

/// No two of the same thing sound quite the same.
const about = (hertz) => hertz * (0.85 + Math.random() * 0.3);

/// Each sound: how soon it may come again (seconds), how long it buzzes the phone (milliseconds) and
/// how it is made.
export const VOICES = {
  step: { apart: 0.05, buzz: 0, play: (l) => hiss('bandpass', about(700), 300, 0.05, 0.12 * l) },
  hit: {
    apart: 0.05, buzz: 18, play: (l) => {
      tone(about(170), 45, 0.2, 0.9 * l);
      hiss('lowpass', about(2600), 300, 0.12, 0.7 * l);
    },
  },
  crack: {
    apart: 0.035, buzz: 0, play: (l) => {
      hiss('bandpass', about(1900), 500, 0.14, 0.75 * l);
      tone(about(320), 90, 0.09, 0.4 * l, 'triangle');
      hiss('highpass', about(2500), 1500, 0.05, 0.35 * l, 0.05);
    },
  },
  bolt: {
    apart: 0.05, buzz: 35, play: (l) => {
      const f = about(1250);
      for (const [times, loud] of [[1, 0.35], [2.76, 0.22], [5.4, 0.12]]) {
        tone(f * times, f * times * 0.99, 0.7, loud * l);
      }
      tone(190, 50, 0.15, 0.8 * l);
    },
  },
  slam: {
    apart: 0.1, buzz: 60, play: (l) => {
      tone(130, 28, 0.55, 1.2 * l);
      hiss('lowpass', 1400, 90, 0.5, 1.0 * l);
    },
  },
  down: {
    apart: 0.3, buzz: 120, play: (l) => {
      tone(90, 24, 1.3, 1.1 * l);
      hiss('lowpass', 900, 60, 1.5, 1.0 * l);
      for (let k = 0; k < 5; k++) hiss('bandpass', about(900), 250, 0.2, 0.5 * l, 0.12 + k * 0.14);
    },
  },
  dash: { apart: 0.2, buzz: 12, play: (l) => hiss('bandpass', 400, 2400, 0.35, 0.5 * l) },
  jump: { apart: 0.2, buzz: 12, play: (l) => tone(160, 420, 0.18, 0.35 * l, 'triangle') },
  spin: {
    apart: 0.2, buzz: 25, play: (l) => {
      hiss('bandpass', 500, 2600, 0.28, 0.7 * l);
      hiss('bandpass', 2600, 500, 0.3, 0.6 * l, 0.26);
    },
  },
  charge: { apart: 0.1, buzz: 15, play: (l) => tone(180 + 260 * l, 240 + 420 * l, 0.22, 0.35, 'triangle') },
  launch: {
    apart: 0.1, buzz: 45, play: (l) => {
      tone(110, 620, 0.22, 0.7 * l, 'triangle');
      tone(150, 40, 0.2, 0.9 * l);
      hiss('lowpass', 700, 2200, 0.18, 0.5 * l);
    },
  },
  shock: {
    apart: 0.1, buzz: 110, play: (l) => {
      tone(420, 30, 0.7, 1.1 * l);
      tone(900, 120, 0.25, 0.4 * l, 'triangle');
      hiss('lowpass', 3000, 90, 0.7, 0.9 * l);
    },
  },
  out: {
    apart: 0.2, buzz: 160, play: (l) => {
      tone(900, 90, 0.9, 0.5 * l, 'triangle');
      tone(120, 26, 0.9, 1.1 * l, 'sine', 0.1);
      hiss('lowpass', 2200, 80, 0.8, 0.8 * l, 0.1);
    },
  },
  grab: {
    apart: 0.1, buzz: 20, play: (l) => {
      tone(260, 520, 0.08, 0.5 * l, 'square');
      tone(120, 70, 0.12, 0.7 * l);
    },
  },
  throw: { apart: 0.1, buzz: 30, play: (l) => hiss('bandpass', 2200, 350, 0.32, 0.9 * l) },
  combo: {
    apart: 0.2, buzz: 60, play: (l) => {
      [784, 988, 1319].forEach((f, k) => tone(f, f, 0.28, 0.4 * l, 'triangle', k * 0.07));
    },
  },
  tick: { apart: 0.2, buzz: 0, play: (l) => tone(880, 880, 0.08, 0.3 * l, 'square') },
  end: {
    apart: 1, buzz: 200, play: (l) => {
      [523, 659, 784, 1047].forEach((f, k) => tone(f, f, 0.5, 0.35 * l, 'triangle', k * 0.11));
    },
  },
};

/// Plays the sound `name`, `loud` from 0 to 1.
export function hear(name, loud) {
  const voice = VOICES[name];
  if (!voice || !audio || audio.state !== 'running') return;
  const now = audio.currentTime;
  if (now - (last[name] ?? -1) < voice.apart) return;
  last[name] = now;
  voice.play(loud);
  if (voice.buzz) globalThis.navigator?.vibrate?.(Math.round(voice.buzz * loud));
}
