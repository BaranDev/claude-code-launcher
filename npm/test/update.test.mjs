import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const {
  isNewer,
  buildInstallArgs,
  updateFromNpm,
  restartUpdated,
} = require("../claude-launcher/bin/update.js");

test("npm installs the exact version and skips its cached package list", () => {
  assert.deepEqual(buildInstallArgs("1.2.3"), [
    "i",
    "-g",
    "--prefer-online",
    "@barandev/claude-launcher@1.2.3",
  ]);
});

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
    readInstalled: () => installed.at(-1),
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

test("a copy that npm does not own never claims an update", async () => {
  const { run, printed, errors } = makeRun({ readInstalled: () => "1.0.1" });
  assert.equal(await run(), 1);
  assert.match(errors.join("\n"), /another place, this copy is still 1\.0\.1/);
  assert.doesNotMatch(printed.join("\n"), /Updated to/);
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

function makeRestart(overrides) {
  const calls = [];
  const errors = [];
  const options = {
    current: "1.0.1",
    isNpx: false,
    fetchLatest: async () => "1.0.9",
    installVersion: (version) => {
      calls.push(["install", version]);
      return 0;
    },
    runNpxVersion: (version) => {
      calls.push(["npx", version]);
      return 21;
    },
    startUpdated: () => {
      calls.push(["updated"]);
      return 22;
    },
    startOld: () => {
      calls.push(["old"]);
      return 23;
    },
    printError: (line) => errors.push(line),
    ...overrides,
  };
  return { run: () => restartUpdated(options), calls, errors };
}

test("restart installs the newest version and starts the updated wrapper", async () => {
  const restart = makeRestart({});
  assert.equal(await restart.run(), 22);
  assert.deepEqual(restart.calls, [["install", "1.0.9"], ["updated"]]);
});

test("restart under npx runs the newest version through npx and never installs", async () => {
  const restart = makeRestart({ isNpx: true });
  assert.equal(await restart.run(), 21);
  assert.deepEqual(restart.calls, [["npx", "1.0.9"]]);
});

test("restart falls back to the old version when npx cannot start", async () => {
  const restart = makeRestart({
    isNpx: true,
    runNpxVersion: () => {
      throw new Error("spawn failed");
    },
  });
  assert.equal(await restart.run(), 23);
  assert.deepEqual(restart.calls, [["old"]]);
});

for (const [isNpx, calls] of [
  [false, [["install", "latest"], ["updated"]]],
  [true, [["npx", "latest"]]],
]) {
  test(`restart leaves the version to npm when the registry check fails (isNpx ${isNpx})`, async () => {
    const restart = makeRestart({
      isNpx,
      fetchLatest: async () => {
        throw new Error("the proxy refused");
      },
    });
    await restart.run();
    assert.deepEqual(restart.calls, calls);
  });
}

test("restart prints the install error and starts the old version when npm fails", async () => {
  const restart = makeRestart({
    installVersion: (version) => {
      restart.calls.push(["install", version]);
      return 1;
    },
  });
  assert.equal(await restart.run(), 23);
  assert.deepEqual(restart.calls, [["install", "1.0.9"], ["old"]]);
  assert.deepEqual(restart.errors, ["claude-launcher: npm could not install 1.0.9"]);
});

test("restart starts the old version when nothing newer exists", async () => {
  const restart = makeRestart({ fetchLatest: async () => "1.0.1" });
  assert.equal(await restart.run(), 23);
  assert.deepEqual(restart.calls, [["old"]]);
});

for (const isNpx of [false, true]) {
  test(`restart ignores a malicious registry version (isNpx ${isNpx})`, async () => {
    const restart = makeRestart({ isNpx, fetchLatest: async () => "1.0.9 & calc" });
    assert.equal(await restart.run(), 23);
    assert.deepEqual(restart.calls, [["old"]]);
  });
}
