// The pad relay end to end, against a running `wrangler dev` (web/test-relay.sh starts one and
// runs this): a game socket and phone sockets in a room, exchanging what worker/relay.mjs says
// they may. Needs Node 22 or newer for its built-in WebSocket.
//
// Usage: node --test web/worker/relay.integration.mjs      (RELAY=http://localhost:8799 by default)
import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { test } from "node:test";

const SITE = (process.env.RELAY || "http://localhost:8799").replace(/\/$/, "");
const SOCKETS = SITE.replace(/^http/, "ws");
const ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const STICKS = '{"l":[0.250,-0.500],"r":[1.000,0.750]}';

const newRoom = () => Array.from(randomBytes(8), (byte) => ALPHABET[byte & 31]).join("");

// A socket in a room, with what it has received queued so a test can ask for the next message.
// `closed` is the close code. When the relay does the closing (code 4001), `wrangler dev` holds
// the connection open about ten seconds after the close has been exchanged, and Node waits for
// it, so the two tests that await that code are slow; nothing is wrong.
class End {
  constructor(room, role) {
    this.received = [];
    this.waiting = [];
    this.closed = new Promise((resolve) => (this.sayClosed = resolve));
    this.socket = new WebSocket(`${SOCKETS}/pad/ws/${room}?role=${role}`);
    this.socket.onmessage = (event) => {
      const waiter = this.waiting.shift();
      if (waiter) waiter(event.data);
      else this.received.push(event.data);
    };
    this.socket.onclose = (event) => this.sayClosed(event.code);
    this.opened = new Promise((resolve, reject) => {
      this.socket.onopen = () => resolve(this);
      this.socket.onerror = () => reject(new Error(`${role} could not connect to ${SOCKETS}`));
    });
  }

  // The next message, or "(nothing)" when none comes within `ms`.
  next(ms = 2000) {
    if (this.received.length > 0) return Promise.resolve(this.received.shift());
    return new Promise((resolve) => {
      const waiter = (data) => {
        clearTimeout(timer);
        resolve(data);
      };
      const timer = setTimeout(() => {
        this.waiting.splice(this.waiting.indexOf(waiter), 1);
        resolve("(nothing)");
      }, ms);
      this.waiting.push(waiter);
    });
  }

  send(message) {
    this.socket.send(message);
  }

  close() {
    this.socket.close();
    return this.closed;
  }
}

const join = (room, role) => new End(room, role).opened;

// A game and a phone in a fresh room, past their greetings.
async function pair() {
  const room = newRoom();
  const host = await join(room, "host");
  assert.equal(await host.next(), '{"pad":false}');
  const pad = await join(room, "pad");
  assert.equal(await pad.next(), '{"host":true}');
  assert.equal(await host.next(), '{"pad":true}');
  return { room, host, pad };
}

test("the site's pages are still served beside the relay", async () => {
  const page = await fetch(`${SITE}/lab/pad/?r=${newRoom()}`);
  assert.equal(page.status, 200);
  assert.match(await page.text(), /<title>Spider Pad<\/title>/);
  const lab = await fetch(`${SITE}/lab/`);
  assert.equal(lab.status, 200);
  assert.match(await lab.text(), /spider_lab_web\.js/);
  const worker = await fetch(`${SITE}/worker/relay.mjs`, { headers: { "Sec-Fetch-Mode": "cors" } });
  assert.doesNotMatch(await worker.text(), /DurableObject/, "the Worker's source is not published");
});

test("only a room, a role and a WebSocket get in", async () => {
  const room = newRoom();
  assert.equal((await fetch(`${SITE}/pad/ws/${room}?role=pad`)).status, 426, "not a WebSocket");
  assert.equal((await fetch(`${SITE}/pad/ws/${room}`)).status, 404, "no role");
  assert.equal((await fetch(`${SITE}/pad/ws/${room}?role=admin`)).status, 404, "no such role");
  assert.equal((await fetch(`${SITE}/pad/ws/short?role=pad`)).status, 404, "not a room code");
  const foreign = await fetch(`${SITE}/pad/ws/${room}?role=pad`, { headers: { Origin: "http://elsewhere.example" } });
  assert.equal(foreign.status, 403, "another site's page");
});

test("sticks reach the game and events reach the phone", async () => {
  const { host, pad } = await pair();
  pad.send(STICKS);
  assert.equal(await host.next(), STICKS);
  for (const event of ["trick:SLIDE STOP", "hit:0.42", "smash", "goal"]) {
    host.send(event);
    assert.equal(await pad.next(), event);
  }
  await Promise.all([host.close(), pad.close()]);
});

test("each end hears when the other comes and goes", async () => {
  const room = newRoom();
  const pad = await join(room, "pad");
  assert.equal(await pad.next(), '{"host":false}', "the phone arrived first");
  const host = await join(room, "host");
  assert.equal(await host.next(), '{"pad":true}', "the game is told a phone is waiting");
  assert.equal(await pad.next(), '{"host":true}');
  await pad.close();
  assert.equal(await host.next(), '{"pad":false}');
  const again = await join(room, "pad");
  assert.equal(await again.next(), '{"host":true}');
  assert.equal(await host.next(), '{"pad":true}');
  await host.close();
  assert.equal(await again.next(), '{"host":false}');
  await again.close();
});

test("what is not a stick message or an event goes nowhere", async () => {
  const { host, pad } = await pair();
  for (const junk of ["", "hello", '{"l":[0,0]}', '{"pad":false}', "smash", "x".repeat(5000)]) pad.send(junk);
  pad.send(new Uint8Array([1, 2, 3]));
  pad.send(STICKS);
  assert.equal(await host.next(), STICKS, "only the sticks arrived");
  for (const junk of ["", "Trick:SLAM", "trick:<b>", '{"host":false}', STICKS, "y".repeat(5000)]) host.send(junk);
  host.send("goal");
  assert.equal(await pad.next(), "goal", "only the event arrived");
  await Promise.all([host.close(), pad.close()]);
});

test("the newest phone steers and every phone gets the events", async () => {
  const { room, host, pad: first } = await pair();
  const second = await join(room, "pad");
  assert.equal(await second.next(), '{"host":true}');
  assert.equal(await host.next(), '{"pad":true}');
  first.send('{"l":[0.900,0.000],"r":[0.000,0.000]}');
  second.send(STICKS);
  assert.equal(await host.next(), STICKS, "the older phone has no say");
  host.send("smash");
  assert.equal(await first.next(), "smash");
  assert.equal(await second.next(), "smash");
  await second.close();
  assert.equal(await host.next(300), "(nothing)", "a phone is still in the room");
  first.send('{"l":[0.100,0.000],"r":[0.000,0.000]}');
  assert.equal(await host.next(), '{"l":[0.100,0.000],"r":[0.000,0.000]}', "the one left steers again");
  await first.close();
  assert.equal(await host.next(), '{"pad":false}');
  await host.close();
});

test("a fifth phone takes the oldest one's place", async () => {
  const { room, host, pad: oldest } = await pair();
  const more = [];
  for (let i = 0; i < 3; i += 1) {
    more.push(await join(room, "pad"));
    assert.equal(await host.next(), '{"pad":true}');
  }
  const fifth = await join(room, "pad");
  assert.equal(await oldest.closed, 4001);
  fifth.send(STICKS);
  assert.equal(await host.next(), '{"pad":true}');
  assert.equal(await host.next(), STICKS);
  await Promise.all([host, fifth, ...more].map((end) => end.close()));
});

test("a second game takes the room from the first", async () => {
  const { room, host: first, pad } = await pair();
  const second = await join(room, "host");
  assert.equal(await second.next(), '{"pad":true}');
  assert.equal(await first.closed, 4001);
  assert.equal(await pad.next(), '{"host":true}');
  pad.send(STICKS);
  assert.equal(await second.next(), STICKS);
  assert.equal(await pad.next(300), "(nothing)", "the phone was never told the game had gone");
  await Promise.all([second.close(), pad.close()]);
});

test("rooms do not hear each other", async () => {
  const a = await pair();
  const b = await pair();
  a.pad.send(STICKS);
  a.host.send("goal");
  assert.equal(await a.host.next(), STICKS);
  assert.equal(await a.pad.next(), "goal");
  assert.equal(await b.host.next(300), "(nothing)");
  assert.equal(await b.pad.next(300), "(nothing)");
  await Promise.all([a.host, a.pad, b.host, b.pad].map((end) => end.close()));
});

test("a flood from a phone is cut to the allowed rate", async () => {
  const { host, pad } = await pair();
  for (let i = 0; i < 400; i += 1) pad.send(STICKS);
  let arrived = 0;
  while ((await host.next(500)) === STICKS) arrived += 1;
  assert.ok(arrived >= 40 && arrived <= 150, `${arrived} of 400 arrived`);
  // After a quiet moment it may send again.
  pad.send(STICKS);
  assert.equal(await host.next(), STICKS);
  await Promise.all([host.close(), pad.close()]);
});

test("sixty messages a second all arrive, and quickly", async () => {
  const { host, pad } = await pair();
  const delays = [];
  for (let i = 0; i < 120; i += 1) {
    const sent = performance.now();
    pad.send(STICKS);
    assert.equal(await host.next(), STICKS, `message ${i}`);
    delays.push(performance.now() - sent);
    await new Promise((resolve) => setTimeout(resolve, 1000 / 60));
  }
  delays.sort((a, b) => a - b);
  console.log(`  local relay round trip: median ${delays[60].toFixed(1)} ms, worst ${delays[119].toFixed(1)} ms`);
  await Promise.all([host.close(), pad.close()]);
});
