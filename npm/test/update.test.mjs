import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { isNewer, updateFromNpm } = require("../claude-launcher/bin/update.js");

function makeRun(overrides) {
  const printed = [];
  const errors = [];
  const installed = [];
  const options = {
    current: "1.0.1",
    isNpx: false,
    fetchLatest: async () => "1.0.2",
    installVersion: (version) => {
      installed.push(version);
      return 0;
    },
    print: (line) => printed.push(line),
    printError: (line) => errors.push(line),
    ...overrides,
  };
  return { run: () => updateFromNpm(options), printed, errors, installed };
}

test("versions compare by number, and odd versions never count as newer", () => {
  assert.equal(isNewer("1.0.10", "1.0.9"), true);
  assert.equal(isNewer("2.0.0", "1.99.99"), true);
  assert.equal(isNewer("1.0.1", "1.0.1"), false);
  assert.equal(isNewer("1.0.0", "1.0.1"), false);
  for (const latest of ["", "1.0", "v1.0.2", "1.0.2-beta", "1.0.2 && rm -rf ~", undefined]) {
    assert.equal(isNewer(latest, "1.0.1"), false, String(latest));
  }
});

test("an older global install updates to the newest version", async () => {
  const { run, printed, installed } = makeRun({});
  assert.equal(await run(), 0);
  assert.deepEqual(installed, ["1.0.2"]);
  assert.match(printed.join("\n"), /1\.0\.1 -> 1\.0\.2/);
  assert.match(printed.at(-1), /Updated to claude-launcher 1\.0\.2/);
});

test("the newest version installs nothing", async () => {
  const { run, printed, installed } = makeRun({ fetchLatest: async () => "1.0.1" });
  assert.equal(await run(), 0);
  assert.deepEqual(installed, []);
  assert.match(printed[0], /1\.0\.1 is the newest version/);
});

test("a registry version that is not plain numbers never reaches npm", async () => {
  const { run, installed } = makeRun({ fetchLatest: async () => "9.9.9 & calc" });
  assert.equal(await run(), 0);
  assert.deepEqual(installed, []);
});

test("npx is told to use @latest and nothing is fetched", async () => {
  let fetched = false;
  const { run, printed, installed } = makeRun({
    isNpx: true,
    fetchLatest: async () => {
      fetched = true;
      return "1.0.2";
    },
  });
  assert.equal(await run(), 0);
  assert.equal(fetched, false);
  assert.deepEqual(installed, []);
  assert.match(printed[0], /npx @barandev\/claude-launcher@latest/);
});

test("offline and npm failures exit with 1", async () => {
  const offline = makeRun({
    fetchLatest: async () => {
      throw new Error("fetch failed");
    },
  });
  assert.equal(await offline.run(), 1);
  assert.match(offline.errors[0], /could not check for updates: fetch failed/);
  const broken = makeRun({ installVersion: () => 1 });
  assert.equal(await broken.run(), 1);
  assert.match(broken.errors[0], /npm could not update it/);
});
