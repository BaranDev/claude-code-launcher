const SCOPE = "@barandev/claude-launcher";
const REPOSITORY = "https://github.com/BaranDev/claude-code-launcher";

const PLATFORMS = [
  { suffix: "win32-x64", os: "win32", cpu: "x64", target: "x86_64-pc-windows-msvc" },
  { suffix: "linux-x64", os: "linux", cpu: "x64", target: "x86_64-unknown-linux-musl" },
  { suffix: "darwin-arm64", os: "darwin", cpu: "arm64", target: "aarch64-apple-darwin" },
  { suffix: "darwin-x64", os: "darwin", cpu: "x64", target: "x86_64-apple-darwin" },
];

function findPlatformPackage(platform, arch) {
  const match = PLATFORMS.find((entry) => entry.os === platform && entry.cpu === arch);
  return match ? `${SCOPE}-${match.suffix}` : null;
}

function describeUnsupported(platform, arch) {
  return [
    `claude-launcher has no prebuilt binary for ${platform}-${arch}.`,
    "Build it from source instead:",
    "  cargo install claude-code-launcher",
    `See the install section of ${REPOSITORY}#readme for the one-line installers.`,
  ].join("\n");
}

function describeMissingPackage(packageName) {
  return [
    `claude-launcher is installed, but its binary package ${packageName} is not.`,
    "Reinstall with optional dependencies enabled (do not pass --omit=optional).",
    "Or build it from source instead:",
    "  cargo install claude-code-launcher",
  ].join("\n");
}

module.exports = { PLATFORMS, SCOPE, findPlatformPackage, describeUnsupported, describeMissingPackage };
