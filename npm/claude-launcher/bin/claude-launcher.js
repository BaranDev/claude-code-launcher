#!/usr/bin/env node
const { spawnSync } = require("node:child_process");
const os = require("node:os");
const { findPlatformPackage, describeUnsupported, describeMissingPackage } = require("./platform.js");
const { fetchLatestVersion, updateFromNpm } = require("./update.js");

function fail(message) {
  process.stderr.write(`${message}\n`);
  process.exit(1);
}

function resolveBinary(packageName) {
  const extension = process.platform === "win32" ? ".exe" : "";
  try {
    return require.resolve(`${packageName}/bin/claude-launcher${extension}`);
  } catch {
    return null;
  }
}

function findBinary() {
  const packageName = findPlatformPackage(process.platform, process.arch);
  if (!packageName) {
    fail(describeUnsupported(process.platform, process.arch));
  }
  const binary = resolveBinary(packageName);
  if (!binary) {
    fail(describeMissingPackage(packageName));
  }
  return binary;
}

function repeatSignal(signal) {
  process.removeAllListeners("SIGINT");
  process.kill(process.pid, signal);
  process.exit(128 + os.constants.signals[signal]);
}

function installVersion(version) {
  const result = spawnSync("npm", ["i", "-g", `@barandev/claude-launcher@${version}`], {
    stdio: "inherit",
    shell: process.platform === "win32",
  });
  return result.status ?? 1;
}

function runUpdate() {
  updateFromNpm({
    current: require("../package.json").version,
    isNpx: __dirname.includes("_npx"),
    fetchLatest: fetchLatestVersion,
    installVersion,
    print: (line) => process.stdout.write(`${line}\n`),
    printError: (line) => process.stderr.write(`${line}\n`),
  }).then((code) => process.exit(code));
}

function main() {
  const args = process.argv.slice(2);
  if (args.length === 1 && args[0] === "update") {
    runUpdate();
    return;
  }
  const binary = findBinary();
  process.on("SIGINT", () => {});
  const result = spawnSync(binary, args, { stdio: "inherit" });
  if (result.error) {
    fail(`claude-launcher: could not start ${binary}: ${result.error.message}`);
  }
  if (result.signal) {
    repeatSignal(result.signal);
  }
  process.exit(result.status ?? 1);
}

main();
