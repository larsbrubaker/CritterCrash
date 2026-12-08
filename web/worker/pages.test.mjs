// Checks the web folder's hand-written pages and JavaScript, since nothing else compiles them:
// that the front page, the game and the lab are joined up, the script inside the controller
// page (web/lab/pad/index.html, which the desktop game also serves) and the relay Worker's
// files. Run by Node: `node --test web/worker/pages.test.mjs` (scripts/gates.sh does).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const file = (path) => fileURLToPath(new URL(path, import.meta.url));

test("the controller page's script parses", () => {
  const page = readFileSync(file("../lab/pad/index.html"), "utf8");
  const scripts = [...page.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((match) => match[1]);
  assert.equal(scripts.length, 1, "one script");
  new vm.Script(scripts[0], { filename: "lab/pad/index.html" });
});

test("the controller page asks nothing of any other site", () => {
  const page = readFileSync(file("../lab/pad/index.html"), "utf8");
  assert.doesNotMatch(page, /https?:\/\//, "no outside address");
  assert.doesNotMatch(page, /<link|<script\s+src|@import|url\(/, "nothing loaded from elsewhere");
});

test("the page and the relay agree on the room code and the close code", () => {
  const page = readFileSync(file("../lab/pad/index.html"), "utf8");
  const rules = readFileSync(file("rules.mjs"), "utf8");
  const pattern = "[A-HJ-NP-Z2-9]{6,12}";
  assert.ok(page.includes(pattern) && rules.includes(pattern), "the same room pattern");
  assert.ok(page.includes("REPLACED = 4001") && rules.includes("REPLACED = 4001"), "the same close code");
});

test("the front page leads to the game and the lab, and the game loads its build", () => {
  const front = readFileSync(file("../index.html"), "utf8");
  assert.match(front, /href="\.\/play\/"/, "a link into the game");
  assert.match(front, /href="\.\/lab\/"/, "a link into the spider lab");
  const scripts = [...front.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((match) => match[1]);
  assert.equal(scripts.length, 1, "one script");
  new vm.Script(scripts[0], { filename: "index.html" });
  // The game sits one folder down from the build web/build.sh writes to web/pkg.
  const game = readFileSync(file("../play/index.html"), "utf8");
  assert.match(game, /from '\.\.\/pkg\/obliterhex_web\.js'/, "the game's loader, one folder up");
  assert.match(game, /href="\.\.\/"/, "a link back to the front page");
});

test("the relay Worker's files parse", () => {
  // --check reads a file as Node would run it without running it; relay.mjs imports
  // cloudflare:workers, which only the Workers runtime has.
  for (const name of ["relay.mjs", "rules.mjs"]) {
    execFileSync(process.execPath, ["--check", file(name)], { stdio: "pipe" });
  }
});
