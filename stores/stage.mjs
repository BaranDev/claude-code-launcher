import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

const REPO = "https://github.com/BaranDev/claude-code-launcher";
const ABOUT = "Find, search and resume every Claude Code chat from every project";
const WINGET_ID = "BaranDev.ClaudeCodeLauncher";

export function readChecksums(text) {
  return Object.fromEntries(
    text
      .split("\n")
      .map((line) => line.trim().split(/\s+/))
      .filter((parts) => parts.length === 2)
      .map(([hash, file]) => [file, hash]),
  );
}

function describeAsset(version, checksums, target) {
  const file = `claude-launcher-${target}`;
  const hash = checksums[file];
  if (!/^[0-9a-f]{64}$/.test(hash ?? "")) throw new Error(`No checksum for ${file}`);
  return { url: `${REPO}/releases/download/v${version}/${file}`, hash };
}

export function buildFormula(version, checksums) {
  const describe = (target) => {
    const { url, hash } = describeAsset(version, checksums, target);
    return `url "${url}"\n      sha256 "${hash}"`;
  };
  return `class ClaudeCodeLauncher < Formula
  desc "${ABOUT}"
  homepage "${REPO}"
  license :cannot_represent

  on_macos do
    on_arm do
      ${describe("aarch64-apple-darwin")}
    end
    on_intel do
      ${describe("x86_64-apple-darwin")}
    end
  end

  on_linux do
    on_intel do
      ${describe("x86_64-unknown-linux-musl")}
    end
  end

  def install
    bin.install Dir["claude-launcher-*"].first => "claude-launcher"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/claude-launcher --version")
  end
end
`;
}

export function buildScoopManifest(version, checksums) {
  const { url, hash } = describeAsset(version, checksums, "x86_64-pc-windows-msvc.exe");
  const manifest = {
    version,
    description: `${ABOUT}. Unofficial.`,
    homepage: REPO,
    license: { identifier: "MIT with Attribution", url: `${REPO}/blob/main/LICENSE` },
    architecture: { "64bit": { url: `${url}#/claude-launcher.exe`, hash } },
    bin: "claude-launcher.exe",
  };
  return `${JSON.stringify(manifest, null, 4)}\n`;
}

function buildWingetFile(type, version, lines) {
  return `# yaml-language-server: $schema=https://aka.ms/winget-manifest.${type}.1.28.0.schema.json

PackageIdentifier: ${WINGET_ID}
PackageVersion: ${version}
${lines.join("\n")}
ManifestType: ${type}
ManifestVersion: 1.28.0
`;
}

export function buildWingetManifests(version, checksums, releaseDate) {
  const { url, hash } = describeAsset(version, checksums, "x86_64-pc-windows-msvc.exe");
  const folder = `manifests/b/BaranDev/ClaudeCodeLauncher/${version}`;
  return {
    [`${folder}/${WINGET_ID}.yaml`]: buildWingetFile("version", version, ["DefaultLocale: en-US"]),
    [`${folder}/${WINGET_ID}.installer.yaml`]: buildWingetFile("installer", version, [
      "MinimumOSVersion: 10.0.17763.0",
      "InstallerType: portable",
      "Commands:",
      "- claude-launcher",
      `ReleaseDate: ${releaseDate}`,
      "Installers:",
      "- Architecture: x64",
      `  InstallerUrl: ${url}`,
      `  InstallerSha256: ${hash.toUpperCase()}`,
    ]),
    [`${folder}/${WINGET_ID}.locale.en-US.yaml`]: buildWingetFile("defaultLocale", version, [
      "PackageLocale: en-US",
      "Publisher: BaranDev",
      "PublisherUrl: https://github.com/BaranDev",
      `PublisherSupportUrl: ${REPO}/issues`,
      `PrivacyUrl: ${REPO}/blob/main/PRIVACY.md`,
      "PackageName: Claude Launcher",
      `PackageUrl: ${REPO}`,
      "License: MIT with Attribution",
      `LicenseUrl: ${REPO}/blob/main/LICENSE`,
      `ShortDescription: ${ABOUT}.`,
      "Description: A session manager for your terminal that warns you before old chats are deleted. Needs Claude Code installed. Unofficial, not affiliated with Anthropic.",
      "Moniker: claude-launcher",
      "Tags:",
      "- claude",
      "- claude-code",
      "- cli",
      "- session-manager",
      "- terminal",
      "- tui",
      `ReleaseNotesUrl: ${REPO}/releases/tag/v${version}`,
    ]),
  };
}

export function buildChocolateyFiles(version, checksums) {
  const { url, hash } = describeAsset(version, checksums, "x86_64-pc-windows-msvc.exe");
  return {
    "claude-code-launcher.nuspec": `<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://schemas.microsoft.com/packaging/2015/06/nuspec.xsd">
  <metadata>
    <id>claude-code-launcher</id>
    <version>${version}</version>
    <title>Claude Launcher</title>
    <authors>BaranDev</authors>
    <owners>BaranDev</owners>
    <projectUrl>${REPO}</projectUrl>
    <packageSourceUrl>https://github.com/BaranDev/homebrew-tap/tree/main/chocolatey</packageSourceUrl>
    <docsUrl>${REPO}/blob/main/GUIDE.md</docsUrl>
    <bugTrackerUrl>${REPO}/issues</bugTrackerUrl>
    <licenseUrl>${REPO}/blob/main/LICENSE</licenseUrl>
    <iconUrl>https://cdn.jsdelivr.net/gh/BaranDev/claude-code-launcher@v${version}/assets/icon.png</iconUrl>
    <requireLicenseAcceptance>false</requireLicenseAcceptance>
    <copyright>BaranDev</copyright>
    <tags>claude claude-code cli session-manager terminal tui</tags>
    <summary>${ABOUT}.</summary>
    <description>${ABOUT}. It warns you before old chats are deleted and brings deleted ones back for 30 days.

Run \`claude-launcher\` in a terminal. Its welcome screen can add the short command \`ccl\`.

It needs [Claude Code](https://docs.anthropic.com/en/docs/claude-code) 2.1.335 or newer and 64-bit Windows.

Unofficial, not affiliated with or endorsed by Anthropic.</description>
    <releaseNotes>${REPO}/releases/tag/v${version}</releaseNotes>
  </metadata>
  <files>
    <file src="tools\\**" target="tools" />
  </files>
</package>
`,
    "tools/chocolateyinstall.ps1": `$ErrorActionPreference = 'Stop'

$download = @{
  PackageName    = $env:ChocolateyPackageName
  FileFullPath   = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Definition) 'claude-launcher.exe'
  Url64bit       = '${url}'
  Checksum64     = '${hash}'
  ChecksumType64 = 'sha256'
}
Get-ChocolateyWebFile @download
`,
  };
}

export function stageStores(version, checksumsPath, outDir, releaseDate) {
  const checksums = readChecksums(readFileSync(checksumsPath, "utf8"));
  const files = {
    "tap/Formula/claude-code-launcher.rb": buildFormula(version, checksums),
    "tap/bucket/claude-code-launcher.json": buildScoopManifest(version, checksums),
  };
  for (const [path, text] of Object.entries(buildWingetManifests(version, checksums, releaseDate))) {
    files[`winget/${path}`] = text;
  }
  for (const [path, text] of Object.entries(buildChocolateyFiles(version, checksums))) {
    files[`tap/chocolatey/${path}`] = text;
  }
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(outDir, path)), { recursive: true });
    writeFileSync(join(outDir, path), text);
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [version, checksumsPath, outDir, releaseDate] = process.argv.slice(2);
  if (!releaseDate) throw new Error("Usage: node stores/stage.mjs <version> <SHA256SUMS> <out folder> <release date>");
  stageStores(version, checksumsPath, outDir, releaseDate);
}
