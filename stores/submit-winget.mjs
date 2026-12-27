import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const UPSTREAM = "microsoft/winget-pkgs";
const WINGET_ID = "BaranDev.ClaudeCodeLauncher";

function callGitHub(args, body) {
  const input = body && JSON.stringify(body);
  const text = execFileSync("gh", ["api", ...args, ...(input ? ["--input", "-"] : [])], { input, encoding: "utf8", stdio: ["pipe", "pipe", "pipe"] });
  return JSON.parse(text);
}

function listFiles(root) {
  return readdirSync(root, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name));
}

const [version, stagedDir] = process.argv.slice(2);
if (!stagedDir) throw new Error("Usage: node stores/submit-winget.mjs <version> <folder with manifests>");

function isInWinget() {
  try {
    callGitHub([`repos/${UPSTREAM}/contents/manifests/b/${WINGET_ID.replace(".", "/")}`]);
    return true;
  } catch (error) {
    if (String(error.stderr).includes("404")) return false;
    throw error;
  }
}

if (!isInWinget()) {
  console.log(`${WINGET_ID} is not in winget yet, run this again after the first version is accepted`);
  process.exit(0);
}

const owner = callGitHub(["user"]).login;
const branch = `${WINGET_ID}-${version}`;
const title = `New version: ${WINGET_ID} version ${version}`;
const open = callGitHub([`repos/${UPSTREAM}/pulls?state=all&head=${owner}:${branch}`]);
if (open.length > 0) {
  console.log(`Already submitted, ${open[0].html_url}`);
  process.exit(0);
}

callGitHub([`repos/${UPSTREAM}/forks`, "--method", "POST"], { default_branch_only: true });
const base = callGitHub([`repos/${UPSTREAM}/git/ref/heads/master`]).object.sha;
callGitHub([`repos/${owner}/winget-pkgs/git/refs`], { ref: `refs/heads/${branch}`, sha: base });
const additions = listFiles(stagedDir).map((path) => ({
  path: path.slice(stagedDir.length + 1).replaceAll("\\", "/"),
  contents: readFileSync(path).toString("base64"),
}));
const reply = callGitHub(["graphql"], {
  query: "mutation ($input: CreateCommitOnBranchInput!) { createCommitOnBranch(input: $input) { commit { url } } }",
  variables: {
    input: {
      branch: { repositoryNameWithOwner: `${owner}/winget-pkgs`, branchName: branch },
      expectedHeadOid: base,
      message: { headline: title },
      fileChanges: { additions },
    },
  },
});
if (reply.errors) throw new Error(JSON.stringify(reply.errors));
const pull = callGitHub([`repos/${UPSTREAM}/pulls`], {
  title,
  head: `${owner}:${branch}`,
  base: "master",
  body: `Release notes are at https://github.com/BaranDev/claude-code-launcher/releases/tag/v${version}`,
});
console.log(pull.html_url);
