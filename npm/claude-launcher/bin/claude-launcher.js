#!/usr/bin/env node
const { spawnSync } = require("node:child_process");
const os = require("node:os");
const { findPlatformPackage, describeUnsupported, describeMissingPackage } = require("./platform.js");
const { fetchLatestVersion, updateFromNpm, restartUpdated } = require("./update.js");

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

const UPDATE_EXIT_CODE = 11;
const RESTARTED_MARKER = "CLAUDE_LAUNCHER_RESTARTED";

function spawnRestarted(command, commandArgs) {
  const result = spawnSync(command, commandArgs, {
    stdio: "inherit",
    shell: process.platform === "win32" && command === "npx",
    env: { ...process.env, [RESTARTED_MARKER]: "1" },
  });
  if (result.error) {
    throw result.error;
  }
  return result.status ?? 1;
}

function restartAfterUpdate(binary, args) {
  return restartUpdated({
    current: require("../package.json").version,
    isNpx: isRunningFromNpx(),
    fetchLatest: fetchLatestVersion,
    installVersion,
    runNpxVersion: (version) =>
      spawnRestarted("npx", ["-y", `@barandev/claude-launcher@${version}`, ...args]),
    startUpdated: () => spawnRestarted(process.execPath, [__filename, ...args]),
    startOld: () => spawnRestarted(binary, args),
    printError: (line) => process.stderr.write(`${line}\n`),
  });
}

function failUpdateLoop() {
  fail("claude-launcher: the update did not take, run npm i -g @barandev/claude-launcher@latest");
}

function isRunningFromNpx() {
  return __dirname.includes("_npx");
}

function failRestart(error) {
  fail(`claude-launcher: could not restart, ${error.message}`);
}

function runUpdate() {
  updateFromNpm({
    current: require("../package.json").version,
    isNpx: isRunningFromNpx(),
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
  if (result.status !== UPDATE_EXIT_CODE) {
    process.exit(result.status ?? 1);
  }
  if (process.env[RESTARTED_MARKER]) {
    failUpdateLoop();
  }
  restartAfterUpdate(binary, args)
    .then((code) => process.exit(code))
    .catch(failRestart);
}

main();
