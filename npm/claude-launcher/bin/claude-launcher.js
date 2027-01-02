#!/usr/bin/env node
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { findPlatformPackage, describeUnsupported, describeMissingPackage } = require("./platform.js");
const { buildInstallArgs, fetchLatestVersion, updateFromNpm, restartUpdated } = require("./update.js");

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

function buildSafeEnv() {
  return { ...process.env, NoDefaultCurrentDirectoryInExePath: "1" };
}

function installVersion(version) {
  const result = spawnSync("npm", buildInstallArgs(version), {
    stdio: "inherit",
    shell: process.platform === "win32",
    env: buildSafeEnv(),
  });
  return result.status ?? 1;
}

function readInstalled() {
  return JSON.parse(fs.readFileSync(path.join(__dirname, "..", "package.json"), "utf8")).version;
}

function spawnRestarted(command, commandArgs) {
  const result = spawnSync(command, commandArgs, {
    stdio: "inherit",
    shell: process.platform === "win32" && command === "npx",
    env: buildSafeEnv(),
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

async function restartUntilClosed(binary, args) {
  let status = 11;
  while (status === 11) {
    status = await restartAfterUpdate(binary, args);
  }
  return status;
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
    readInstalled,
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
  if (result.status !== 11) {
    process.exit(result.status ?? 1);
  }
  restartUntilClosed(binary, args)
    .then((code) => process.exit(code))
    .catch(failRestart);
}

main();
