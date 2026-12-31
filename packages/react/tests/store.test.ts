// Tests for ClientCoreStore against generated sample bindings and a fake binding.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
import { ClientCoreStore } from "../src/store.ts";

const bindingsDir = process.env.AID_WASM_BINDINGS_DIR;
const bindingsPath = bindingsDir
  ? path.join(bindingsDir, "sample_client_core.js")
  : "";
const hasBindings = Boolean(bindingsDir && fs.existsSync(bindingsPath));

if (!hasBindings) {
  throw new Error(
    "AID_WASM_BINDINGS_DIR is missing or sample_client_core.js does not exist",
  );
}

const require = createRequire(import.meta.url);
const { SampleApp } = require(bindingsPath);

function validConfig() {
  return { api_base_url: "https://example.test", environment: "test", max_items: 10 };
}

function catalogItem(id: string, title: string) {
  return { id, title, completed: false };
}

function makeFakeBinding() {
  let revision = 1;
  let state = { count: 0 };
  const observers = new Set<(snapshot: any) => void>();
  const binding: any = {
    observerCount: 0,
    closeCalls: 0,
    snapshot() {
      return { revision, state, closed: false };
    },
    dispatch(event: any) {
      if (event.kind === "increment") {
        revision += 1;
        state = { count: state.count + 1 };
      }
      return {
        snapshot: { revision, state, closed: false },
        effects: [],
        cancelled_effects: [],
        ignored: false,
        queued: false,
        later_errors: [],
      };
    },
    addObserver(callback: (snapshot: any) => void) {
      observers.add(callback);
      binding.observerCount = observers.size;
      return { value: observers.size };
    },
    removeObserver(token: any) {
      for (const callback of [...observers]) {
        void callback;
      }
      observers.delete([...observers][0] as never);
      binding.observerCount = observers.size;
      return true;
    },
    close() {
      binding.closeCalls += 1;
      return [];
    },
    emit(snapshot: any) {
      for (const callback of [...observers]) {
        callback(snapshot);
      }
    },
    currentRevision() {
      return revision;
    },
  };
  return binding;
}

test("initial snapshot and state are exposed from generated bindings", () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  assert.equal(store.getSnapshot().revision, 0);
  assert.equal(store.getSnapshot().closed, false);
  assert.deepEqual(store.getState().items, []);
  assert.equal(store.getLastError(), undefined);
});

test("dispatch updates state and notifies subscribers", () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  let notifications = 0;
  const unsubscribe = store.subscribe(() => {
    notifications += 1;
  });
  const loaded = store.dispatch({ kind: "load_items" });
  assert.equal(loaded.ok, true);
  if (!loaded.ok) return;
  const effect = loaded.value.effects.find((e: any) => e.kind === "fetch_items");
  assert.ok(effect);
  const result = store.submitEffectResult(effect.effect_id, {
    kind: "items_loaded",
    items: [catalogItem("1", "One")],
  });
  assert.equal(result.ok, true);
  assert.equal(store.getState().items.length, 1);
  assert.equal(store.getState().items[0].id, "1");
  assert.ok(notifications > 0);
  unsubscribe();
});

test("dispatch returns effects for load_items", () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  const outcome = store.dispatch({ kind: "load_items" });
  assert.equal(outcome.ok, true);
  if (!outcome.ok) return;
  assert.ok(outcome.value.effects.some((e: any) => e.kind === "fetch_items"));
});

test("domain error is returned as typed domain error and stored as lastError", () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  const loaded = store.dispatch({ kind: "load_items" });
  assert.equal(loaded.ok, true);
  if (!loaded.ok) return;
  const effect = loaded.value.effects.find((e: any) => e.kind === "fetch_items");
  store.submitEffectResult(effect.effect_id, {
    kind: "items_loaded",
    items: [catalogItem("1", "One")],
  });
  const result = store.dispatch({ kind: "select_item", item_id: "   " });
  assert.equal(result.ok, false);
  if (result.ok) return;
  assert.equal(result.error.kind, "domain");
  assert.equal(store.getLastError()?.kind, "domain");
  store.clearError();
  assert.equal(store.getLastError(), undefined);
});

test("older revision does not replace a newer snapshot", () => {
  const fake = makeFakeBinding();
  const store = new ClientCoreStore(fake);
  store.dispatch({ kind: "increment" });
  const newer = store.getSnapshot();
  assert.equal(newer.revision, 2);
  fake.emit({ revision: 1, state: { count: 99 }, closed: false });
  assert.equal(store.getSnapshot(), newer);
  assert.equal(store.getState().count, 1);
});

test("unsubscribing the last listener removes the binding observer", () => {
  const fake = makeFakeBinding();
  const store = new ClientCoreStore(fake);
  const unsubscribe1 = store.subscribe(() => {});
  const unsubscribe2 = store.subscribe(() => {});
  assert.equal(fake.observerCount, 1);
  unsubscribe1();
  assert.equal(fake.observerCount, 1);
  unsubscribe2();
  assert.equal(fake.observerCount, 0);
});

test("close removes the observer and closes the binding", () => {
  const fake = makeFakeBinding();
  const store = new ClientCoreStore(fake);
  store.subscribe(() => {});
  assert.equal(fake.observerCount, 1);
  const cancelled = store.close();
  assert.deepEqual(cancelled, []);
  assert.equal(fake.observerCount, 0);
  assert.equal(fake.closeCalls, 1);
  assert.deepEqual(store.close(), []);
  assert.equal(fake.closeCalls, 1);
});
