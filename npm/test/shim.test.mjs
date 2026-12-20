import { test } from "node:test";
import assert from "node:assert/strict";
import { findPlatformPackage, describeUnsupported, describeMissingPackage } from "../claude-launcher/bin/platform.js";

test("maps the four supported platforms", () => {
  assert.equal(findPlatformPackage("win32", "x64"), "@barandev/claude-launcher-win32-x64");
  assert.equal(findPlatformPackage("linux", "x64"), "@barandev/claude-launcher-linux-x64");
  assert.equal(findPlatformPackage("darwin", "arm64"), "@barandev/claude-launcher-darwin-arm64");
  assert.equal(findPlatformPackage("darwin", "x64"), "@barandev/claude-launcher-darwin-x64");
});

test("unsupported platform names the fallback", () => {
  assert.equal(findPlatformPackage("linux", "arm64"), null);
  const message = describeUnsupported("linux", "arm64");
  assert.match(message, /linux-arm64/);
  assert.match(message, /cargo install --git https:\/\/github.com\/BaranDev\/claude-code-launcher/);
});

test("a supported platform with a missing package asks for optional dependencies", () => {
  const message = describeMissingPackage("@barandev/claude-launcher-win32-x64");
  assert.match(message, /@barandev\/claude-launcher-win32-x64/);
  assert.match(message, /--omit=optional/);
  assert.match(message, /cargo install --git https:\/\/github.com\/BaranDev\/claude-code-launcher/);
  assert.doesNotMatch(message, /no prebuilt binary/);
});
