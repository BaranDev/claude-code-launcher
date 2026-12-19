#!/usr/bin/env node
const { spawnSync } = require("node:child_process");
const { findPlatformPackage, describeUnsupported } = require("./platform.js");

function resolveBinary() {
  const packageName = findPlatformPackage(process.platform, process.arch);
  if (!packageName) {
    return null;
  }
  const extension = process.platform === "win32" ? ".exe" : "";
  try {
    return require.resolve(`${packageName}/bin/claude-launcher${extension}`);
  } catch {
    return null;
  }
}

function main() {
  const binary = resolveBinary();
  if (!binary) {
    process.stderr.write(`${describeUnsupported(process.platform, process.arch)}\n`);
    process.exit(1);
  }
  process.on("SIGINT", () => {});
  const result = spawnSync(binary, process.argv.slice(2), { stdio: "inherit" });
  if (result.signal) {
    process.kill(process.pid, result.signal);
    return;
  }
  process.exit(result.status ?? 1);
}

main();
