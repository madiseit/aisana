// T70.0a: the old name stays out of the code. Everything allowed below is what TASKS.md T70.0 keeps on purpose:
// changing it would break installed copies, phones or files the user already has.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const OLD = /decka|декк/i;

/** Whole files that may hold the old name. */
const FILES = [
  /^tools\/old-name\.test\.mjs$/, // this list
  /^tools\/rebrand\//, // the inventory of the first rename (T48.3), history
  /^shared\/fixtures\/apk-update\//, // a real release under the old name
  /^client\/android\/app\/src\/main\/java\/app\/decka\//, // the Android package and its plugins
  /^agent\/src-tauri\/installer\/hooks\.nsh$/, // cleans up installations of the old name
  /^tools\/check-i18n\.mjs$/, // the guard of the visible strings names what it forbids
];

/** Pieces of text allowed anywhere. */
const TEXT = [
  /app[./\\]decka[\w.]*/gi, // identifiers of the programs and the Android package
  /decka2\b|decka v2 keys|decka-pair-v2/g, // labels of the encryption
  /Decka(Install|Turn)(Plugin)?/g, // Android plugins
  /decka\.[A-Za-z0-9_.]+\.v1|decka\.window(Style|Theme)|decka\.other/g, // stored settings of the phone and the window
  /decka-backup|\.decka(?![\w-])|"decka"(?=\])/g, // the backup format and its old extension
  /eq_ignore_ascii_case\("decka"\)/g,
  /deckaVersion|decka_version/g,
  /\.decka-signing|decka-release\.(jks|pass)|keyAlias "decka"/g, // signing keys
  /DECKA_(?=[A-Z_"`${}]|x\b)/g, // variables of the old name are still read
  /(name: |"name": |"const": )"decka"/g, // the answer of /health
  /github\.com\/[\w-]+\/decka[\w-]*|evil\.com\/decka|iqonkz\/decka[\w-]*/gi, // old release addresses
  /Software\\decka|decka\.invalid/g,
  /name=\\"Decka\\"|rule\|Decka|decka\.exe|\("Decka"\.into/g, // firewall rules of old installations
  /Decka-(?=[0-9"]|Setup)/g, // files of old releases
  /"decka-agent(\.exe)?"|\\\\decka-agent\.exe/g, // the program under its old file name is still recognised
];

/** Allowed in one file only. */
const ONLY = {
  // The move of the folders of the old name, and its tests.
  "agent/core/src/migrate.rs": [/const OLD: &str = "Decka";|Decka[/\\]|join\("Decka\b|"Decka\/|decka\.log/g],
  "agent/core/src/backup.rs": [/\bdecka(?=: )|manifest\.decka/g],
  "agent/core/tests/backup.rs": [/"decka":/g], // the field of the manifest
};

test("the old name appears only where it is kept on purpose", () => {
  const files = execFileSync("git", ["ls-files", "shared", "client", "agent", "ui", "installer", "tools"], { cwd: root, encoding: "utf8", maxBuffer: 1e8 })
    .split("\n")
    .filter((f) => f && !FILES.some((re) => re.test(f)) && !/\.(png|webp|jpg|ico|jar|wav|mp4|onnx|ttf|woff2|icns|apk|sig|keystore)$/.test(f));
  const found = [];
  for (const file of files) {
    if (OLD.test(file)) found.push(`${file}: the file name`);
    readFileSync(`${root}/${file}`, "utf8")
      .split("\n")
      .forEach((line, i) => {
        const rest = [...TEXT, ...(ONLY[file] ?? [])].reduce((s, re) => s.replace(re, ""), line);
        if (OLD.test(rest)) found.push(`${file}:${i + 1}: ${line.trim().slice(0, 140)}`);
      });
  }
  assert.deepEqual(found, []);
});
