// The pad relay's rules, as plain functions with no Cloudflare in them, so Node can test them
// (rules.test.mjs): which addresses are rooms, which messages each end may send, and how fast.
// relay.mjs is the Worker that applies them.

// A room code: 6 to 12 characters from the 32 the game uses (capitals and digits without
// I, O, 0 and 1). crates/spider-pad/src/relay.rs makes them, 8 long.
const ROOM_PATH = /^\/pad\/ws\/([A-HJ-NP-Z2-9]{6,12})$/;

// The path every relay address starts with; wrangler.toml sends only these to the Worker first.
export const RELAY_PREFIX = "/pad/ws/";

// The close code a socket gets when a newer one takes its place. A page that sees it does not
// reconnect, or two phones would throw each other out for ever.
export const REPLACED = 4001;

// How many phones one room holds. The newest one steers; all of them get the game's events.
export const MAX_PADS = 4;

// What each end may send: the longest message in characters, how many a second on average, and
// how many at once after a quiet moment. The phone sends its sticks 60 times a second while
// they move. The game's events are a few a second, but it may name a held trick on every one
// of its 60 steps a second, and that must not use up the room a hit or a smash needs.
export const LIMITS = {
  pad: { maxLength: 96, perSecond: 90, burst: 45 },
  host: { maxLength: 64, perSecond: 90, burst: 45 },
};

// A socket that has had this many messages in a row refused for coming too fast is closed.
export const MAX_REFUSED_IN_A_ROW = 300;

// The room and role an address names, or null when it is not a relay address:
// /pad/ws/<room>?role=host (the game) or ?role=pad (a phone).
export function parseTarget(url) {
  const match = ROOM_PATH.exec(url.pathname);
  const role = url.searchParams.get("role");
  if (!match || (role !== "host" && role !== "pad")) return null;
  return { room: match[1], role };
}

// Whether a request's Origin header lets it use the relay on `host`: a browser page may only
// reach the relay of the site it came from. A client that sends no Origin is not a browser page.
export function originAllowed(origin, host) {
  if (origin === null || origin === undefined || origin === "") return true;
  try {
    return new URL(origin).host === host;
  } catch {
    return false;
  }
}

// One number of a stick message: -1 to 1 with up to three decimals.
const AXIS = "-?[01](?:\\.\\d{1,3})?";
const STICKS = new RegExp(`^\\{"l":\\[${AXIS},${AXIS}\\],"r":\\[${AXIS},${AXIS}\\]\\}$`);

// Whether `text` is the phone's stick message, exactly as the page writes it:
// {"l":[x,y],"r":[x,y]}. Nothing else a phone sends reaches the game.
export function isStickMessage(text) {
  return typeof text === "string" && text.length <= LIMITS.pad.maxLength && STICKS.test(text);
}

// Whether `text` is an event the game may send the phones: a short word, then perhaps a colon
// and a short plain value (trick:SLIDE STOP, hit:0.42, smash, goal).
const EVENT = /^[a-z]{1,12}(?::[A-Za-z0-9 ._-]{1,40})?$/;
export function isEvent(text) {
  return typeof text === "string" && text.length <= LIMITS.host.maxLength && EVENT.test(text);
}

// A token bucket: `burst` messages at once, refilled at `perSecond`. take(now) spends one and
// says whether there was one to spend; `now` is in milliseconds.
export class Bucket {
  constructor({ perSecond, burst }, now) {
    this.perSecond = perSecond;
    this.burst = burst;
    this.tokens = burst;
    this.at = now;
    this.refusedInARow = 0;
  }

  take(now) {
    const elapsed = Math.max(0, now - this.at);
    this.at = now;
    this.tokens = Math.min(this.burst, this.tokens + (elapsed / 1000) * this.perSecond);
    if (this.tokens < 1) {
      this.refusedInARow += 1;
      return false;
    }
    this.tokens -= 1;
    this.refusedInARow = 0;
    return true;
  }

  // Whether this sender has ignored the limit for so long that its socket should be closed.
  get abusive() {
    return this.refusedInARow >= MAX_REFUSED_IN_A_ROW;
  }
}
