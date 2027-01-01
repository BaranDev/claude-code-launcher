import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, existsSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const stageScript = fileURLToPath(new URL("../stage.mjs", import.meta.url));

const releaseAssets = [
  "claude-launcher-x86_64-pc-windows-msvc.exe",
  "claude-launcher-x86_64-unknown-linux-musl",
  "claude-launcher-aarch64-apple-darwin",
  "claude-launcher-x86_64-apple-darwin",
];

function stageFakeRelease(version) {
  const root = mkdtempSync(join(tmpdir(), "stage-test-"));
  const dist = join(root, "dist");
  const out = join(root, "out");
  mkdirSync(dist);
  for (const asset of releaseAssets) {
    writeFileSync(join(dist, asset), "fake binary");
  }
  execFileSync(process.execPath, [stageScript, version, dist, out]);
  return out;
}

function readPackageJson(out, name) {
  return JSON.parse(readFileSync(join(out, name, "package.json"), "utf8"));
}

test("stage pins every platform package to the release version", () => {
  const out = stageFakeRelease("1.2.3");
  const main = readPackageJson(out, "claude-launcher");
  assert.equal(main.version, "1.2.3");
  assert.deepEqual(main.bin, {
    "claude-launcher": "bin/claude-launcher.js",
    ccl: "bin/claude-launcher.js",
  });
  assert.deepEqual(main.optionalDependencies, {
    "@barandev/claude-launcher-win32-x64": "1.2.3",
    "@barandev/claude-launcher-linux-x64": "1.2.3",
    "@barandev/claude-launcher-darwin-arm64": "1.2.3",
    "@barandev/claude-launcher-darwin-x64": "1.2.3",
  });
  assert.ok(existsSync(join(out, "claude-launcher", "bin", "platform.js")));
  assert.ok(existsSync(join(out, "claude-launcher", "bin", "claude-launcher.js")));
  assert.equal(
    readFileSync(join(out, "claude-launcher", "CHANGELOG.md"), "utf8"),
    readFileSync(new URL("../../CHANGELOG.md", import.meta.url), "utf8"),
  );
});

test("platform packages carry os, cpu and the binary", () => {
  const out = stageFakeRelease("1.2.3");
  const windows = readPackageJson(out, "claude-launcher-win32-x64");
  assert.equal(windows.name, "@barandev/claude-launcher-win32-x64");
  assert.equal(windows.version, "1.2.3");
  assert.deepEqual(windows.os, ["win32"]);
  assert.deepEqual(windows.cpu, ["x64"]);
  assert.deepEqual(windows.files, ["bin"]);
  assert.ok(existsSync(join(out, "claude-launcher-win32-x64", "bin", "claude-launcher.exe")));
});

test("every platform package has a readme that points to the main package", () => {
  const out = stageFakeRelease("1.2.3");
  for (const suffix of ["win32-x64", "linux-x64", "darwin-arm64", "darwin-x64"]) {
    const readme = readFileSync(join(out, `claude-launcher-${suffix}`, "README.md"), "utf8");
    assert.ok(readme.startsWith(`# @barandev/claude-launcher-${suffix}\n`));
    assert.match(readme, /^npm i -g @barandev\/claude-launcher$/m);
  }
});

test("unix binaries are executable", { skip: process.platform === "win32" }, () => {
  const out = stageFakeRelease("1.2.3");
  const mode = statSync(join(out, "claude-launcher-linux-x64", "bin", "claude-launcher")).mode;
  assert.ok(mode & 0o100);
});

test("the npm page shows a picture where the README has the film", () => {
  const out = stageFakeRelease("1.2.3");
  const readme = readFileSync(join(out, "claude-launcher", "README.md"), "utf8");
  assert.doesNotMatch(readme, /<\/?video/);
  assert.match(readme, /\[!\[[^\]]+\]\(https:\/\/raw\.githubusercontent\.com\/[^)]+\/assets\/tutorials\/general\.webp\)\]\(https:\/\/github\.com\/user-attachments\/assets\//);
});
