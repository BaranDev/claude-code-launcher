function parseVersion(text) {
  const match = /^(\d+)\.(\d+)\.(\d+)$/.exec(String(text));
  return match ? match.slice(1).map(Number) : null;
}

function isNewer(latest, current) {
  const next = parseVersion(latest);
  const now = parseVersion(current);
  if (!next || !now) {
    return false;
  }
  const difference = next.map((part, index) => part - now[index]).find((delta) => delta !== 0);
  return difference > 0;
}

function buildInstallArgs(version) {
  return ["i", "-g", "--prefer-online", `@barandev/claude-launcher@${version}`];
}

async function fetchLatestVersion() {
  const response = await fetch("https://registry.npmjs.org/@barandev/claude-launcher/latest");
  if (!response.ok) {
    throw new Error(`the npm registry answered ${response.status}`);
  }
  return (await response.json()).version;
}

async function updateFromNpm({
  current,
  isNpx,
  fetchLatest,
  installVersion,
  readInstalled,
  print,
  printError,
}) {
  if (isNpx) {
    print("npx @barandev/claude-launcher@latest always runs the newest version.");
    return 0;
  }
  let latest;
  try {
    latest = await fetchLatest();
  } catch (error) {
    printError(`claude-launcher: could not check for updates: ${error.message}`);
    return 1;
  }
  if (!isNewer(latest, current)) {
    print(`claude-launcher ${current} is the newest version.`);
    return 0;
  }
  print(`Updating claude-launcher ${current} -> ${latest}`);
  const status = installVersion(latest);
  if (status !== 0) {
    printError("claude-launcher: npm could not update it, see its message above");
    return 1;
  }
  if (readInstalled() !== latest) {
    printError(
      `claude-launcher: npm put ${latest} in another place, this copy is still ${current}. Update it with the tool you installed it with.`,
    );
    return 1;
  }
  print(`Updated to claude-launcher ${latest}.`);
  return 0;
}

async function findNewerVersion({ current, fetchLatest }) {
  try {
    const latest = await fetchLatest();
    return isNewer(latest, current) ? latest : null;
  } catch {
    return "latest";
  }
}

async function restartUpdated({
  current,
  isNpx,
  fetchLatest,
  installVersion,
  runNpxVersion,
  startUpdated,
  startOld,
  printError,
}) {
  const latest = await findNewerVersion({ current, fetchLatest });
  if (!latest) {
    return startOld();
  }
  if (isNpx) {
    try {
      return runNpxVersion(latest);
    } catch {
      return startOld();
    }
  }
  if (installVersion(latest) !== 0) {
    printError(`claude-launcher: npm could not install ${latest}`);
    return startOld();
  }
  return startUpdated();
}

module.exports = { isNewer, buildInstallArgs, fetchLatestVersion, updateFromNpm, restartUpdated };
