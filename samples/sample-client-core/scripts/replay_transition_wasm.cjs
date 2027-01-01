#!/usr/bin/env node
"use strict";
/* Replay the transition conformance fixture through generated WASM bindings. */

const fs = require("fs");
const path = require("path");

function defaultFixturePath() {
  return path.resolve(__dirname, "..", "..", "..", "crates", "aid-mvvm-router", "fixtures", "transitions", "navigation_transitions.json");
}

function parseArgs(argv) {
  let bindingsDir = null;
  let fixture = null;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--bindings-dir") {
      bindingsDir = argv[++i];
    } else if (arg.startsWith("--bindings-dir=")) {
      bindingsDir = arg.slice("--bindings-dir=".length);
    } else if (!arg.startsWith("-")) {
      fixture = arg;
    }
  }
  if (!bindingsDir) {
    throw new Error("--bindings-dir is required");
  }
  return { bindingsDir, fixture: fixture || defaultFixturePath() };
}

function findJsEntry(bindingsDir) {
  const candidates = [
    path.join(bindingsDir, "aid_mvvm_router.js"),
    path.join(bindingsDir, "aid-mvvm-router.js"),
    path.join(bindingsDir, "wasm", "aid_mvvm_router.js"),
    path.join(bindingsDir, "aid_mvvm_router", "aid_mvvm_router.js"),
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  // Fall back to the first .js file that mentions the export.
  const stack = [bindingsDir];
  while (stack.length) {
    const dir = stack.pop();
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) stack.push(full);
      else if (entry.name.endsWith(".js")) {
        try {
          const text = fs.readFileSync(full, "utf8");
          if (text.includes("replay_transition_conformance_json") || text.includes("replayTransitionConformanceJson")) {
            return full;
          }
        } catch (_) {}
      }
    }
  }
  throw new Error(`generated WASM bindings not found under ${bindingsDir}`);
}

function findExport(module) {
  const names = ["replay_transition_conformance_json", "replayTransitionConformanceJson"];
  const holders = [module, module && module.default, module && module.exports];
  for (const holder of holders) {
    if (!holder) continue;
    for (const name of names) {
      if (typeof holder[name] === "function") return holder[name];
    }
  }
  return null;
}

async function main() {
  const { bindingsDir, fixture } = parseArgs(process.argv.slice(2));
  const entry = findJsEntry(bindingsDir);
  const mod = require(entry);
  // wasm-bindgen generated modules usually need an async init call.
  if (typeof mod.default === "function") {
    const wasmPath = entry.replace(/\.js$/, ".wasm");
    try {
      await mod.default(fs.existsSync(wasmPath) ? { module_or_path: wasmPath } : undefined);
    } catch (_) {
      await mod.default();
    }
  }
  const replay = findExport(mod);
  if (!replay) {
    throw new Error(`replay_transition_conformance_json export not found in ${entry}`);
  }
  const fixtureJson = fs.readFileSync(fixture, "utf8");
  const result = replay(fixtureJson);
  const parsed = typeof result === "string" ? JSON.parse(result) : result;
  if (!parsed || parsed.ok !== true) {
    throw new Error(`transition replay did not report ok: ${JSON.stringify(result)}`);
  }
  console.log(`ok: transition conformance replay passed for ${parsed.cases} case(s)`);
}

main().catch((error) => {
  console.error(`error: transition replay failed: ${error && error.message ? error.message : error}`);
  process.exit(1);
});
