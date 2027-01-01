import assert from "node:assert/strict";
import { test } from "node:test";
import { buildChocolateyFiles, buildFormula, buildScoopManifest, buildWingetManifests, readChecksums } from "./stage.mjs";

const TARGETS = ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-unknown-linux-musl", "x86_64-pc-windows-msvc.exe"];
const checksums = readChecksums(TARGETS.map((target, index) => `${String(index + 1).repeat(64)}  claude-launcher-${target}\n`).join(""));

test("the Homebrew formula pairs every download with its own checksum", () => {
  const formula = buildFormula("9.8.7", checksums);
  TARGETS.slice(0, 3).forEach((target, index) => {
    assert.match(formula, new RegExp(`v9\\.8\\.7/claude-launcher-${target}"\\n\\s+sha256 "${String(index + 1).repeat(64)}"`));
  });
});

test("the Scoop manifest names the exe and its checksum", () => {
  const manifest = JSON.parse(buildScoopManifest("9.8.7", checksums));
  assert.equal(manifest.version, "9.8.7");
  assert.equal(manifest.architecture["64bit"].hash, "4".repeat(64));
  assert.ok(manifest.architecture["64bit"].url.endsWith("/v9.8.7/claude-launcher-x86_64-pc-windows-msvc.exe#/claude-launcher.exe"));
});

test("winget gets three files in the folder of the version", () => {
  const files = buildWingetManifests("9.8.7", checksums, "2026-01-02");
  assert.equal(Object.keys(files).length, 3);
  for (const [path, text] of Object.entries(files)) {
    assert.ok(path.startsWith("manifests/b/BaranDev/ClaudeCodeLauncher/9.8.7/"));
    assert.match(text, /^PackageVersion: 9\.8\.7$/m);
  }
  const listing = files["manifests/b/BaranDev/ClaudeCodeLauncher/9.8.7/BaranDev.ClaudeCodeLauncher.locale.en-US.yaml"];
  assert.match(listing, /^PrivacyUrl: https:\/\/github\.com\/BaranDev\/claude-code-launcher\/blob\/main\/PRIVACY\.md$/m);
});

test("Chocolatey downloads the exe and checks it", () => {
  const files = buildChocolateyFiles("9.8.7", checksums);
  assert.match(files["claude-code-launcher.nuspec"], /<version>9\.8\.7<\/version>/);
  assert.match(files["claude-code-launcher.nuspec"], /<file src="tools\\\*\*" target="tools" \/>/);
  const script = files["tools/chocolateyinstall.ps1"];
  assert.match(script, /\/v9\.8\.7\/claude-launcher-x86_64-pc-windows-msvc\.exe'/);
  assert.ok(script.includes(`'${"4".repeat(64)}'`));
});

test("a missing or odd checksum stops everything", () => {
  assert.throws(() => buildFormula("9.8.7", {}), /No checksum/);
  assert.throws(() => buildScoopManifest("9.8.7", readChecksums("oops  claude-launcher-x86_64-pc-windows-msvc.exe\n")), /No checksum/);
});
