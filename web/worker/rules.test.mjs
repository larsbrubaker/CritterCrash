// Tests of the pad relay's rules (rules.mjs), run by Node: `node --test web/worker/rules.test.mjs`
// (scripts/gates.sh does). The relay itself is tested against a running `wrangler dev` by
// relay.integration.mjs.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  Bucket,
  LIMITS,
  MAX_REFUSED_IN_A_ROW,
  isEvent,
  isStickMessage,
  originAllowed,
  parseTarget,
} from "./rules.mjs";

const target = (address) => parseTarget(new URL(address, "https://obliterhex.com"));

test("an address names a room and a role", () => {
  assert.deepEqual(target("/pad/ws/ABCDEFGH?role=host"), { room: "ABCDEFGH", role: "host" });
  assert.deepEqual(target("/pad/ws/Z9Y8X7?role=pad"), { room: "Z9Y8X7", role: "pad" });
  assert.deepEqual(target("/pad/ws/ABCDEFGHJKLM?role=pad&x=1"), { room: "ABCDEFGHJKLM", role: "pad" });
});

test("anything else is not a relay address", () => {
  for (const bad of [
    "/pad/ws/ABCDEFGH",
    "/pad/ws/ABCDEFGH?role=admin",
    "/pad/ws/ABCDE?role=pad",
    "/pad/ws/ABCDEFGHJKLMN?role=pad",
    "/pad/ws/abcdefgh?role=pad",
    "/pad/ws/ABCDEFG0?role=pad",
    "/pad/ws/ABCDEFGI?role=pad",
    "/pad/ws/ABCDEFGH/more?role=pad",
    "/pad/ws/?role=pad",
    "/lab/pad/?r=ABCDEFGH&role=pad",
  ]) {
    assert.equal(target(bad), null, bad);
  }
});

test("a page may only use its own site's relay", () => {
  assert.ok(originAllowed("https://obliterhex.com", "obliterhex.com"));
  assert.ok(originAllowed("http://192.168.1.20:8787", "192.168.1.20:8787"));
  assert.ok(originAllowed(null, "obliterhex.com"), "not a browser page");
  assert.ok(!originAllowed("https://example.com", "obliterhex.com"));
  assert.ok(!originAllowed("https://obliterhex.com.example.com", "obliterhex.com"));
  assert.ok(!originAllowed("null", "obliterhex.com"));
});

test("a phone may send its sticks and nothing else", () => {
  for (const good of [
    '{"l":[0.000,0.000],"r":[0.000,0.000]}',
    '{"l":[-1.000,1.000],"r":[0.5,-0.25]}',
    '{"l":[0,1],"r":[-1,0]}',
  ]) {
    assert.ok(isStickMessage(good), good);
  }
  for (const bad of [
    "",
    "hello",
    '{"l":[0,0]}',
    '{"r":[0,0],"l":[0,0]}',
    '{"l":[2,0],"r":[0,0]}',
    '{"l":[0.1234,0],"r":[0,0]}',
    '{"l":[0,0],"r":[0,0],"x":1}',
    '{"l":[0,0],"r":[0,0]} ',
    '{"pad":true}',
    "trick:SLAM",
    new Uint8Array(4),
  ]) {
    assert.ok(!isStickMessage(bad), String(bad));
  }
});

test("the game may send short plain events and nothing else", () => {
  for (const good of ["trick:SLAM", "trick:SLIDE STOP", "trick:REAR UP", "hit:0.42", "hit:1.00", "smash", "goal"]) {
    assert.ok(isEvent(good), good);
  }
  for (const bad of [
    "",
    "Trick:SLAM",
    "trick:",
    "trick:<b>SLAM</b>",
    'trick:"SLAM"',
    "goal\n",
    '{"host":true}',
    '{"l":[0,0],"r":[0,0]}',
    "x".repeat(LIMITS.host.maxLength + 1),
    "trick:" + "A".repeat(41),
  ]) {
    assert.ok(!isEvent(bad), bad);
  }
});

test("a bucket lets a burst through, then the steady rate", () => {
  const bucket = new Bucket({ perSecond: 10, burst: 5 }, 0);
  let passed = 0;
  for (let i = 0; i < 20; i += 1) passed += bucket.take(0) ? 1 : 0;
  assert.equal(passed, 5, "the burst");
  assert.ok(!bucket.take(50), "half a token is not one");
  assert.ok(bucket.take(100), "a tenth of a second buys one");
  assert.ok(!bucket.take(100));
  passed = 0;
  for (let i = 0; i < 20; i += 1) passed += bucket.take(10_000) ? 1 : 0;
  assert.equal(passed, 5, "a long quiet refills only to the burst");
});

test("the phone's own rate passes untouched", () => {
  const bucket = new Bucket(LIMITS.pad, 0);
  for (let i = 1; i <= 600; i += 1) {
    assert.ok(bucket.take((i * 1000) / 60), `message ${i} at 60 a second`);
  }
  assert.ok(!bucket.abusive);
});

test("a sender that keeps ignoring the limit is marked for closing", () => {
  const bucket = new Bucket(LIMITS.pad, 0);
  for (let i = 0; i < LIMITS.pad.burst + MAX_REFUSED_IN_A_ROW - 1; i += 1) bucket.take(0);
  assert.ok(!bucket.abusive);
  bucket.take(0);
  assert.ok(bucket.abusive);
  assert.ok(bucket.take(60_000), "after a quiet minute it may send again");
  assert.ok(!bucket.abusive);
});
