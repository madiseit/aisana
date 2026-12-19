import assert from "node:assert/strict";
import { test } from "node:test";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { collect, installerName, nsisName } from "./collect-release.mjs";
import { isNewer, latestJson, parseLatest, REPO } from "./lib/latest-json.mjs";

const input = { version: "0.11.0", notes: "Rings, one-click update.\n", signature: "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQo=\n", installerName: "Decka-Setup-0.11.0.exe", pubDate: "2026-11-21T12:00:00Z" };

test("latest.json has what tauri-plugin-updater reads", () => {
  const json = latestJson(input);
  assert.equal(json.version, "0.11.0");
  assert.equal(json.pub_date, "2026-11-21T12:00:00Z");
  assert.equal(json.notes, "Rings, one-click update.");
  assert.equal(json.platforms["windows-x86_64"].url, "https://github.com/madiseit/aisana/releases/download/v0.11.0/Decka-Setup-0.11.0.exe");
  assert.equal(json.platforms["windows-x86_64"].signature, "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQo=");
});

test("a manifest is read back; a broken one is refused", () => {
  const text = JSON.stringify(latestJson(input));
  assert.deepEqual(parseLatest(text), { version: "0.11.0", notes: "Rings, one-click update.", signature: "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQo=", url: "https://github.com/madiseit/aisana/releases/download/v0.11.0/Decka-Setup-0.11.0.exe" });
  assert.equal(parseLatest("not json"), null);
  assert.equal(parseLatest(JSON.stringify({ version: "0.11.0", platforms: {} })), null);
  const foreign = latestJson(input);
  foreign.platforms["windows-x86_64"].url = "https://example.com/Aisana.exe";
  assert.equal(parseLatest(JSON.stringify(foreign)), null);
});

test("no signature or a pre-release version: nothing is written", () => {
  assert.throws(() => latestJson({ ...input, signature: " " }), /signature is empty/);
  assert.throws(() => latestJson({ ...input, version: "0.11.0-beta.1" }), /stable/);
});

// T53.2: the update the agent downloads is the file of this release: the endpoint the plugin reads is the repository of
// `latest.json`, and its Windows entry names the installer `collect-release` puts into the release.
test("the updater endpoint, latest.json and the installer of the release agree", () => {
  const conf = JSON.parse(readFileSync(new URL("../agent/src-tauri/tauri.conf.json", import.meta.url), "utf8"));
  const [endpoint] = conf.plugins.updater.endpoints;
  assert.equal(endpoint, `https://github.com/${REPO}/releases/latest/download/latest.json`);
  assert.ok(String(conf.plugins.updater.pubkey ?? "").length > 40, "the updater checks a signature");
  const json = latestJson({ ...input, version: "0.81.0", installerName: installerName("0.81.0") });
  const picked = parseLatest(JSON.stringify(json));
  assert.equal(picked.url, `https://github.com/${REPO}/releases/download/v0.81.0/Aisana-Setup-0.81.0.exe`);
  assert.deepEqual(Object.keys(json.platforms), ["windows-x86_64"]);
  // An older or the same version is not offered.
  assert.equal(isNewer(picked.version, "0.81.0"), false);
  assert.equal(isNewer(picked.version, "0.80.1"), true);
});

// T59.3: the release has the installer window for the site and the NSIS installer for the one-click update.
/** A repository after `npm run release:agent` of 1.2.3, with or without the installer window. */
function fakeBuild({ shell = true } = {}) {
  const root = mkdtempSync(join(tmpdir(), "aisana-release-"));
  const put = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  for (const p of ["package.json", "shared/package.json", "ui/package.json", "client/package.json", "agent/package.json", "installer/ui/package.json", "agent/src-tauri/tauri.conf.json"]) put(p, '{ "version": "1.2.3" }');
  put("Cargo.toml", '[workspace.package]\nversion = "1.2.3"\n');
  put("client/android/app/build.gradle", 'versionCode 10203\nversionName "1.2.3"\n');
  put("CHANGELOG.md", "# Changelog\n\n## 1.2.3\n\n- New look.\n");
  put("target/release/bundle/nsis/Aisana_1.2.3_x64-setup.exe", "nsis");
  put("target/release/bundle/nsis/Aisana_1.2.3_x64-setup.exe.sig", "c2lnbmF0dXJl\n");
  if (shell) put("target/release/aisana-setup.exe", "window");
  return root;
}

test("the release: Aisana-Setup (window) and Aisana-nsis (+ .sig), both in SHA256SUMS, latest.json on the nsis", () => {
  const { out, names } = collect(fakeBuild(), { sign: false });
  assert.equal(nsisName("1.2.3"), "Aisana-1.2.3-nsis.exe");
  assert.deepEqual(names, ["Aisana-Setup-1.2.3.exe", "Aisana-1.2.3-nsis.exe", "Aisana-1.2.3-nsis.exe.sig"]);
  assert.deepEqual(readdirSync(out).sort(), ["Aisana-1.2.3-nsis.exe", "Aisana-1.2.3-nsis.exe.sig", "Aisana-Setup-1.2.3.exe", "SHA256SUMS.txt", "latest.json", "notes.md"]);
  assert.equal(readFileSync(join(out, "Aisana-Setup-1.2.3.exe"), "utf8"), "window");
  assert.equal(readFileSync(join(out, "Aisana-1.2.3-nsis.exe"), "utf8"), "nsis");
  const sums = readFileSync(join(out, "SHA256SUMS.txt"), "utf8").trim().split("\n").map((l) => l.split("  ")[1]);
  assert.deepEqual(sums, ["Aisana-Setup-1.2.3.exe", "Aisana-1.2.3-nsis.exe"]);
  const latest = parseLatest(readFileSync(join(out, "latest.json"), "utf8"));
  assert.equal(latest.url, `https://github.com/${REPO}/releases/download/v1.2.3/Aisana-1.2.3-nsis.exe`);
  assert.equal(latest.signature, "c2lnbmF0dXJl");

  // Without the window the release is not collected.
  assert.throws(() => collect(fakeBuild({ shell: false }), { sign: false }), /installer window/);
});

test("version comparison: only a newer stable version counts", () => {
  assert.equal(isNewer("0.11.0", "0.10.2"), true);
  assert.equal(isNewer("0.10.10", "0.10.9"), true);
  assert.equal(isNewer("0.10.2", "0.10.2"), false);
  assert.equal(isNewer("0.9.9", "0.10.0"), false);
  assert.equal(isNewer("1.0.0-beta.1", "0.10.0"), false);
});
