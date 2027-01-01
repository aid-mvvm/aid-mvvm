// Checks that the packed WASM npm tarball installs into a separate project.
// Verifies that the installed sample bindings run and load items.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

function crateVersion() {
  const cargoToml = path.resolve(__dirname, "../../Cargo.toml");
  const contents = fs.readFileSync(cargoToml, "utf8");
  let inPackage = false;
  for (const line of contents.split(/\r?\n/)) {
    if (/^\[package\]/.test(line)) {
      inPackage = true;
      continue;
    }
    if (/^\[/.test(line)) {
      inPackage = false;
    }
    if (inPackage) {
      const match = line.match(/^version\s*=\s*"([^"]+)"/);
      if (match) {
        return match[1];
      }
    }
  }
  throw new Error(`could not determine version from ${cargoToml}`);
}

function findJsFiles(dir) {
  const results = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...findJsFiles(fullPath));
    } else if (entry.isFile() && entry.name.endsWith(".js")) {
      results.push(fullPath);
    }
  }
  return results;
}

test("installs the packed WASM npm tarball into a separate project and runs the sample", () => {
  const tarball = process.env.WASM_NPM_TARBALL;
  if (!tarball) {
    throw new Error(
      "WASM_NPM_TARBALL is not set. Run samples/sample-client-core/scripts/pack-wasm-npm.sh first.",
    );
  }
  const tarballPath = path.resolve(tarball);
  assert.ok(fs.existsSync(tarballPath), `tarball not found at ${tarballPath}`);

  const projectDir = fs.mkdtempSync(path.join(os.tmpdir(), "wasm-npm-"));
  try {
    fs.writeFileSync(
      path.join(projectDir, "package.json"),
      JSON.stringify(
        { name: "wasm-npm-consumer", version: "0.0.0", private: true },
        null,
        2,
      ) + "\n",
    );

    const install = spawnSync(
      "npm",
      [
        "install",
        "--ignore-scripts",
        "--no-audit",
        "--no-fund",
        "--package-lock=false",
        tarballPath,
      ],
      {
        cwd: projectDir,
        encoding: "utf8",
        env: {
          ...process.env,
          npm_config_cache: path.join(projectDir, ".npm-cache"),
        },
      },
    );
    assert.equal(
      install.status,
      0,
      `npm install failed (status=${install.status}): ${install.stdout} ${install.stderr}`,
    );

    const installedDir = path.join(
      projectDir,
      "node_modules",
      "sample-client-core",
    );
    for (const expected of [
      "package.json",
      "sample_client_core.js",
      "sample_client_core.d.ts",
      "sample_client_core_bg.wasm",
      "sample_client_core_bg.wasm.d.ts",
    ]) {
      assert.ok(
        fs.existsSync(path.join(installedDir, expected)),
        `expected installed file: ${expected}`,
      );
    }
    const snippetsDir = path.join(installedDir, "snippets");
    assert.ok(fs.existsSync(snippetsDir), "expected installed snippets directory");
    assert.ok(
      findJsFiles(snippetsDir).length > 0,
      "expected at least one .js file under snippets/",
    );

    const installedPackageJson = JSON.parse(
      fs.readFileSync(path.join(installedDir, "package.json"), "utf8"),
    );
    assert.equal(installedPackageJson.name, "sample-client-core");
    assert.equal(installedPackageJson.version, crateVersion());

    const { SampleApp } = require(
      path.join(installedDir, "sample_client_core.js"),
    );
    const app = new SampleApp({
      api_base_url: "https://example.test",
      environment: "test",
      max_items: 10,
    });
    try {
      const outcome = app.dispatch({ kind: "load_items" });
      const effect = outcome.effects.find((e) => e.kind === "fetch_items");
      assert.ok(effect, "expected a fetch_items effect");
      const loaded = app.submitEffectResult(effect.effect_id, {
        kind: "items_loaded",
        items: [{ id: "a", title: "Alpha", completed: false }],
      });
      assert.equal(typeof loaded, "object");
      assert.ok(loaded !== null);
      assert.ok(
        JSON.stringify(loaded.snapshot).includes('"a"'),
        `expected loaded item id "a" in snapshot: ${JSON.stringify(loaded.snapshot)}`,
      );
    } finally {
      app.close();
    }
  } finally {
    fs.rmSync(projectDir, { recursive: true, force: true });
  }
});
