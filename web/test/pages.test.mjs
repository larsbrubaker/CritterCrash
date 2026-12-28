// Checks the web folder's hand-written pages and JavaScript, since the gates compile nothing else
// there: that the game's page loads its build, that the controller page (web/public/pad, which the
// desktop game also serves) stands on its own, and that every sound has a voice. Run by Node:
// `node --test web/test/pages.test.mjs` (scripts/gates.sh does).
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const file = (path) => fileURLToPath(new URL(path, import.meta.url));
const read = (path) => readFileSync(file(path), "utf8");
const pad = read("../public/pad/index.html");

test("the controller page's script parses", () => {
  const scripts = [...pad.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((match) => match[1]);
  assert.equal(scripts.length, 1, "one script");
  new vm.Script(scripts[0], { filename: "pad/index.html" });
});

test("the controller page asks nothing of any other site", () => {
  assert.doesNotMatch(pad, /https?:\/\//, "no outside address");
  assert.doesNotMatch(pad, /<link|<script\s+src|@import|url\(/, "nothing loaded from elsewhere");
});

test("the controller page and the engine's phone link agree", () => {
  const room = read("../../libs/GFG-Engine/crates/gfg-pad/src/room.rs");
  assert.ok(room.includes("/api/pads/{room}?role={role}&key={key}"), "the relay's address");
  assert.ok(pad.includes('"/api/pads/" + room + "?role=pad&key="'), "and the page's");
  assert.ok(pad.includes("[A-HJ-NP-Z2-9]{6,12}"), "the room codes the relay takes");
  const link = read("../../critter-crash-web/src/link.rs");
  assert.ok(link.includes("pad/") && pad.includes('.get("pad")'), "where the code leads");
});

test("the game's page loads its build, and nothing from the root of the site", () => {
  const page = read("../index.html");
  const main = read("../src/main.js");
  assert.match(page, /src="\.\/src\/main\.js"/);
  assert.match(main, /critter_crash_web\.js/);
  assert.match(main, /critter_crash_web_bg\.wasm/);
  assert.doesNotMatch(page, /(src|href)=["']\//, "it is served from /play/critter-crash/");
  assert.ok(existsSync(file("../public/favicon.svg")));
});

test("every sound the game makes has a voice", async () => {
  const { VOICES } = await import("../src/sound.js");
  const source = read("../../crates/critter-crash/src/lab.rs");
  const names = [...source.matchAll(/Sound::\w+ => "(\w+)"/g)].map((match) => match[1]);
  assert.ok(names.length > 5, "the game's sounds");
  assert.deepEqual(Object.keys(VOICES).sort(), names.sort());
});

test("the controller page hears everything a brawl tells a phone", () => {
  const view = read("../../crates/critter-crash/src/view.rs");
  const brawl = read("../../crates/critter-crash/src/brawl.rs");
  assert.ok(view.includes('"you:PLAYER {}:#{:06x}"') && pad.includes('kind === "you"'));
  for (const word of ["out", "win"]) {
    assert.ok(brawl.includes(`"${word}".into()`) && pad.includes(`kind === "${word}"`), word);
  }
});
