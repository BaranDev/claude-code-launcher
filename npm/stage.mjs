import { cpSync, mkdirSync, rmSync, writeFileSync, readFileSync, copyFileSync, chmodSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const here = dirname(fileURLToPath(import.meta.url));
const mainSource = join(here, "claude-launcher");
const { PLATFORMS, SCOPE } = require(join(mainSource, "bin", "platform.js"));

function writeJson(path, value) {
  writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
}

function stageMainPackage(version, outDir) {
  const target = join(outDir, "claude-launcher");
  mkdirSync(target, { recursive: true });
  cpSync(join(mainSource, "bin"), join(target, "bin"), { recursive: true });
  const manifest = JSON.parse(readFileSync(join(mainSource, "package.json"), "utf8"));
  manifest.version = version;
  manifest.optionalDependencies = Object.fromEntries(
    PLATFORMS.map((platform) => [`${SCOPE}-${platform.suffix}`, version]),
  );
  writeJson(join(target, "package.json"), manifest);
  copyFileSync(join(here, "..", "LICENSE"), join(target, "LICENSE"));
  const readme = readFileSync(join(here, "..", "README.md"), "utf8");
  writeFileSync(join(target, "README.md"), readme.replace(/<\/?video[^>]*>\r?\n/g, ""));
  copyFileSync(join(here, "..", "CHANGELOG.md"), join(target, "CHANGELOG.md"));
}

function buildPlatformReadme(platform) {
  const name = `${SCOPE}-${platform.suffix}`;
  return `# ${name}

The ${platform.suffix} program for [Claude Launcher](https://github.com/BaranDev/claude-code-launcher), an unofficial tool that finds and resumes every Claude Code chat.

**You do not need to install this package yourself.** Install the main one and npm picks the right program for your computer.

\`\`\`sh
npm i -g ${SCOPE}
ccl
\`\`\`

## What is inside

- One prebuilt program in \`bin\`, written in Rust
- No install scripts and no dependencies

## Check where it came from

GitHub Actions builds the program from the public source and publishes it with a signed record of the build. This checks the signatures of the npm packages in your project.

\`\`\`sh
npm audit signatures
\`\`\`

The [guide](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#safe-by-design) explains what the launcher reads, writes and sends. The [security policy](https://github.com/BaranDev/claude-code-launcher/blob/main/SECURITY.md) says how to report a problem.
`;
}

function stagePlatformPackage(platform, version, distDir, outDir) {
  const isWindows = platform.os === "win32";
  const extension = isWindows ? ".exe" : "";
  const target = join(outDir, `claude-launcher-${platform.suffix}`);
  const binary = join(target, "bin", `claude-launcher${extension}`);
  mkdirSync(join(target, "bin"), { recursive: true });
  copyFileSync(join(distDir, `claude-launcher-${platform.target}${extension}`), binary);
  if (!isWindows) {
    chmodSync(binary, 0o755);
  }
  writeJson(join(target, "package.json"), {
    name: `${SCOPE}-${platform.suffix}`,
    version,
    description: `The ${platform.suffix} binary for claude-launcher, an unofficial tool that finds and resumes every Claude Code chat`,
    license: "SEE LICENSE IN LICENSE",
    repository: {
      type: "git",
      url: "git+https://github.com/BaranDev/claude-code-launcher.git",
    },
    os: [platform.os],
    cpu: [platform.cpu],
    files: ["bin"],
  });
  writeFileSync(join(target, "README.md"), buildPlatformReadme(platform));
  copyFileSync(join(here, "..", "LICENSE"), join(target, "LICENSE"));
}

function main() {
  const [version, distDir, outDir] = process.argv.slice(2);
  if (!version || !distDir || !outDir) {
    process.stderr.write("usage: node npm/stage.mjs <version> <dist-dir> <out-dir>\n");
    process.exit(1);
  }
  rmSync(outDir, { recursive: true, force: true });
  stageMainPackage(version, outDir);
  for (const platform of PLATFORMS) {
    stagePlatformPackage(platform, version, distDir, outDir);
  }
}

main();
