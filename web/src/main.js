// Loads the game (critter-crash-web, built into public/pkg) into the page's canvas. The pkg files
// keep their names from build to build, so each is asked for with this build's stamp: without it a
// phone would go on playing an old copy after a release.
import { hear } from './sound.js';

// The game calls this for everything there is to hear.
globalThis.labHear = hear;

const touch = matchMedia('(pointer: coarse)').matches;
// A phone's screen has up to three dots to a pixel each way. Two look as sharp in the hand, and are
// half as many to draw.
if (touch && devicePixelRatio > 2) {
  Object.defineProperty(window, 'devicePixelRatio', { get: () => 2, configurable: true });
}

const status = document.getElementById('status');
const pkg = (name) => new URL(`./pkg/${name}?v=${__BUILD_ID__}`, document.baseURI).href;
try {
  const { default: init } = await import(/* @vite-ignore */ pkg('critter_crash_web.js'));
  await init({ module_or_path: pkg('critter_crash_web_bg.wasm') });
  const play = () => {
    status.remove();
    document.getElementById('game').focus();
  };
  // A browser lets a page make sound once a finger has come off the screen, and thumbs that go
  // down on the sticks stay there: so a phone is asked for one tap first.
  if (touch) {
    status.replaceChildren(document.getElementById('lesson').content);
    status.className = 'ready';
    status.addEventListener('click', play, { once: true });
  } else {
    play();
  }
} catch (error) {
  status.textContent = 'Critter Crash could not start: ' + error;
}
