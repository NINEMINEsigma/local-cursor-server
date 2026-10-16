import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, extname, join, relative, resolve } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (path) => readFileSync(join(root, path), "utf8");
const json = (path) => JSON.parse(read(path));

function* sources(directory) {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) {
      yield* sources(path);
    } else if ([".rs", ".ts", ".tsx"].includes(extname(path))) {
      yield path;
    }
  }
}

test("advertising and original updater implementations stay removed", () => {
  for (const path of [
    "server/src/control/ads.rs",
    "apps/desktop/src/shell/ads",
    "apps/desktop/src/shared/store/updateStore.ts",
    "apps/desktop/src-tauri/src/update",
  ]) {
    assert.equal(existsSync(join(root, path)), false, path);
  }
});

test("runtime sources have no private service, promotion or original update entrypoints", () => {
  const forbidden = /tab\.leokun\.cn|docs\.leokun\.cn|baocode-dev|EASTER_EGG_CATEGORY|useUpdateStore|check_portable_update|install_portable_update|tauri_plugin_updater|@tauri-apps\/plugin-updater|\/api\/promotions|ADS_ENDPOINT/;
  for (const directory of ["server/src", "apps/desktop/src", "apps/desktop/src-tauri/src"]) {
    for (const path of sources(join(root, directory))) {
      assert.doesNotMatch(readFileSync(path, "utf8"), forbidden, relative(root, path));
    }
  }
});

test("desktop packaging and permissions do not enable the original updater", () => {
  const config = json("apps/desktop/src-tauri/tauri.conf.json");
  assert.equal(config.identifier, "com.local-cursor-server");
  assert.equal(config.productName, "本地cursor服务器");
  assert.equal(Boolean(config.bundle.createUpdaterArtifacts), false);
  assert.equal(config.plugins?.updater, undefined);
  const capability = json("apps/desktop/src-tauri/capabilities/default.json");
  for (const permission of capability.permissions) {
    assert.doesNotMatch(String(permission), /updater|portable-update/);
  }
  const manifest = json("apps/desktop/package.json");
  assert.equal(manifest.dependencies["@tauri-apps/plugin-updater"], undefined);
  assert.doesNotMatch(read("apps/desktop/src-tauri/Cargo.toml"), /tauri-plugin-updater/);
});

test("fork documentation stays free of private promotions", () => {
  for (const path of ["README.md", "README-CN.md"]) {
    assert.doesNotMatch(read(path), /baocode-dev|docs\.leokun\.cn|t\.me\/|trendshift\.io|QQ 群/);
  }
});

test("embedded prompts keep platform-independent LF line endings", () => {
  const directory = "server/prompt";
  assert.match(read(".gitattributes"), /\/server\/prompt\/\*\* text eol=lf/);
  for (const path of readdirSync(join(root, directory), { recursive: true })) {
    if ([".md", ".json"].includes(extname(path))) {
      assert.doesNotMatch(read(join(directory, path)), /\r/, path);
    }
  }
});

test("the upstream MIT copyright and license are preserved", () => {
  const license = read("LICENSE");
  assert.match(license, /MIT License/);
  assert.match(license, /Copyright \(c\) 2026 leookun/);
  assert.match(license, /Permission is hereby granted/);
});
