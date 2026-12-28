// Checks the web folder's hand-written pages and JavaScript, since nothing else compiles them:
// that the front page and the lab are joined up, the script inside the controller
// page (web/lab/pad/index.html, which the desktop game also serves) and the relay Worker's
// files. Run by Node: `node --test web/worker/pages.test.mjs` (scripts/gates.sh does).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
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

test("the front page leads to the lab, and shows only pictures the site has", () => {
  const front = readFileSync(file("../index.html"), "utf8");
  assert.match(front, /href="\.\/lab\/"/, "a link into the spider lab");
  const pictures = [...front.matchAll(/(?:src|href)="\.\/(img\/[^"]+)"/g)].map((match) => match[1]);
  assert.ok(pictures.length > 1, "pictures");
  for (const picture of pictures) assert.ok(existsSync(file(`../${picture}`)), picture);
  const scripts = [...front.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((match) => match[1]);
  assert.equal(scripts.length, 1, "one script");
  new vm.Script(scripts[0], { filename: "index.html" });
});

test("the old game's address leads to the lab, and the lab loads its build", () => {
  const rules = readFileSync(file("../_redirects"), "utf8").split("\n").filter((line) => line && !line.startsWith("#"));
  assert.deepEqual(rules, ["/play /lab/ 302", "/play/* /lab/ 302"]);
  const lab = readFileSync(file("../lab/index.html"), "utf8");
  assert.match(lab, /from '\.\/pkg\/spider_lab_web\.js'/, "the lab's loader, beside the page");
  assert.match(lab, /from '\.\/sound\.js'/, "and its sounds");
});

test("every sound the lab makes has a voice", async () => {
  const { VOICES } = await import("../lab/sound.js");
  const source = readFileSync(file("../../crates/spider-lab/src/lab.rs"), "utf8");
  const names = [...source.matchAll(/Sound::\w+ => "(\w+)"/g)].map((match) => match[1]);
  assert.ok(names.length > 5, "the lab's sounds");
  assert.deepEqual(Object.keys(VOICES).sort(), names.sort());
});

test("the relay Worker's files parse", () => {
  // --check reads a file as Node would run it without running it; relay.mjs imports
  // cloudflare:workers, which only the Workers runtime has.
  for (const name of ["relay.mjs", "rules.mjs"]) {
    execFileSync(process.execPath, ["--check", file(name)], { stdio: "pipe" });
  }
});
