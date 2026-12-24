import { test } from "node:test";
import assert from "node:assert/strict";
import { chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { findPlatformPackage } from "../claude-launcher/bin/platform.js";

const source = fileURLToPath(new URL("../claude-launcher", import.meta.url));

function writeScript(file, lines) {
  writeFileSync(file, ["#!/bin/sh", ...lines, ""].join("\n"));
  chmodSync(file, 0o755);
}

test("the launcher can update twice in the same window", { skip: process.platform === "win32" }, () => {
  const root = mkdtempSync(path.join(tmpdir(), "ccl-restart-"));
  try {
    const wrapper = path.join(root, "wrapper");
    cpSync(source, wrapper, { recursive: true });
    const platformPackage = findPlatformPackage(process.platform, process.arch);
    const packageDir = path.join(wrapper, "node_modules", platformPackage);
    mkdirSync(path.join(packageDir, "bin"), { recursive: true });
    writeFileSync(path.join(packageDir, "package.json"), "{}");
    const starts = path.join(root, "starts");
    writeScript(path.join(packageDir, "bin", "claude-launcher"), [
      `echo start >> "${starts}"`,
      `[ "$(wc -l < "${starts}")" -lt 3 ] && exit 11`,
      "exit 0",
    ]);
    const installs = path.join(root, "installs");
    mkdirSync(path.join(root, "bin"));
    writeScript(path.join(root, "bin", "npm"), [`echo "$@" >> "${installs}"`]);
    const registry = path.join(root, "registry.cjs");
    writeFileSync(registry, 'globalThis.fetch = async () => ({ ok: true, json: async () => ({ version: "9.9.9" }) });');
    const result = spawnSync(process.execPath, [path.join(wrapper, "bin", "claude-launcher.js")], {
      encoding: "utf8",
      env: {
        ...process.env,
        NODE_OPTIONS: `--require ${registry}`,
        PATH: `${path.join(root, "bin")}:/usr/bin:/bin`,
      },
    });
    assert.equal(result.stderr, "");
    assert.equal(result.status, 0);
    assert.equal(readFileSync(installs, "utf8").trim().split("\n").length, 2);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
