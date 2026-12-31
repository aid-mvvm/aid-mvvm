// Tests for React hooks against generated sample bindings and fake bindings.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
import React, { useEffect, useState } from "react";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { renderToString } from "react-dom/server";
import { hydrateRoot } from "react-dom/client";
import { ClientCoreStore } from "../src/store.ts";
import {
  useClientCoreDispatch,
  useClientCoreEffects,
  useClientCoreError,
  useClientCoreSnapshot,
  useClientCoreStore,
} from "../src/hooks.ts";

const bindingsDir = process.env.AID_WASM_BINDINGS_DIR;
const bindingsPath = bindingsDir
  ? path.join(bindingsDir, "sample_client_core.js")
  : "";
if (!bindingsDir || !fs.existsSync(bindingsPath)) {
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

function initialSnapshot(): any {
  return {
    revision: 0,
    state: {
      environment: "test",
      items: [],
      selected_item_id: undefined,
      loading: false,
      last_error: undefined,
      navigation: {
        active_tab: undefined,
        active_stack: [],
        modals: [],
        current_route: { kind: "home" },
        serialized_current: { path: "/", params: [] },
      },
    },
    closed: false,
  };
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
    removeObserver() {
      observers.delete([...observers][0] as never);
      binding.observerCount = observers.size;
      return true;
    },
    close() {
      binding.closeCalls += 1;
      return [];
    },
    emit(snapshot: any) {
      for (const callback of [...observers]) callback(snapshot);
    },
  };
  return binding;
}

function render(element: React.ReactElement) {
  const container = document.createElement("div");
  document.body.appendChild(container);
  let root: ReturnType<typeof createRoot> | undefined;
  act(() => {
    root = createRoot(container);
    root.render(element);
  });
  return {
    container,
    unmount() {
      act(() => {
        root?.unmount();
      });
      container.remove();
    },
  };
}

test("state updates when dispatching load_items and submitting items_loaded", async () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  let captured: any;
  function Probe() {
    const snapshot = useClientCoreSnapshot(store, initialSnapshot());
    const { dispatch, submitEffectResult } = useClientCoreDispatch(store);
    captured = { snapshot, dispatch, submitEffectResult };
    return React.createElement("div", null, `items:${snapshot.state.items.length}`);
  }
  const { container, unmount } = render(React.createElement(Probe));
  assert.equal(container.textContent, "items:0");
  await act(async () => {
    const outcome = captured.dispatch({ kind: "load_items" });
    assert.equal(outcome.ok, true);
    const effect = outcome.value.effects.find((e: any) => e.kind === "fetch_items");
    captured.submitEffectResult(effect.effect_id, {
      kind: "items_loaded",
      items: [catalogItem("1", "One")],
    });
  });
  assert.equal(container.textContent, "items:1");
  unmount();
});

test("effects are delivered to the effect handler for load_items", async () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  const seen: any[] = [];
  let captured: any;
  function Probe() {
    const handleEffects = useClientCoreEffects((effect: any) => {
      seen.push(effect);
    });
    const { dispatch } = useClientCoreDispatch(store);
    captured = { dispatch, handleEffects };
    return React.createElement("div", null, "probe");
  }
  const { unmount } = render(React.createElement(Probe));
  await act(async () => {
    const outcome = captured.dispatch({ kind: "load_items" });
    assert.equal(outcome.ok, true);
    captured.handleEffects(outcome.value.effects);
  });
  assert.ok(seen.some((e) => e.kind === "fetch_items"));
  unmount();
});

test("domain error is returned and observed through useClientCoreError", async () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  let captured: any;
  function Probe() {
    const error = useClientCoreError(store);
    const { dispatch, submitEffectResult } = useClientCoreDispatch(store);
    captured = { error, dispatch, submitEffectResult };
    return React.createElement("div", null, error ? `error:${error.kind}` : "ok");
  }
  const { container, unmount } = render(React.createElement(Probe));
  await act(async () => {
    const loaded = captured.dispatch({ kind: "load_items" });
    const effect = loaded.value.effects.find((e: any) => e.kind === "fetch_items");
    captured.submitEffectResult(effect.effect_id, {
      kind: "items_loaded",
      items: [catalogItem("1", "One")],
    });
    const result = captured.dispatch({ kind: "select_item", item_id: "   " });
    assert.equal(result.ok, false);
    assert.equal(result.error.kind, "domain");
  });
  assert.equal(captured.error.kind, "domain");
  assert.equal(container.textContent, "error:domain");
  unmount();
});

test("unmounting a snapshot subscriber removes the binding observer", () => {
  const fake = makeFakeBinding();
  const store = new ClientCoreStore(fake);
  function Probe() {
    const snapshot = useClientCoreSnapshot(store, { revision: 1, state: { count: 0 }, closed: false });
    return React.createElement("div", null, `count:${snapshot.state.count}`);
  }
  const { unmount } = render(React.createElement(Probe));
  assert.equal(fake.observerCount, 1);
  unmount();
  assert.equal(fake.observerCount, 0);
});

test("unmounting useClientCoreStore closes the store", async () => {
  const fake = makeFakeBinding();
  function Probe() {
    const { store, status } = useClientCoreStore(() => fake);
    return React.createElement("div", null, `status:${status}:${store ? "yes" : "no"}`);
  }
  const { container, unmount } = render(React.createElement(Probe));
  await act(async () => {});
  assert.equal(container.textContent, "status:ready:yes");
  unmount();
  assert.equal(fake.closeCalls, 1);
});

test("server rendering uses the initial snapshot and hydrates without mismatch", async () => {
  const initial = initialSnapshot();
  function Probe() {
    const [store, setStore] = useState<any>(null);
    useEffect(() => {
      if (!store) {
        setStore(new ClientCoreStore(new SampleApp(validConfig())));
      }
    }, [store]);
    const snapshot = useClientCoreSnapshot(store, initial);
    return React.createElement(
      "div",
      null,
      `env:${snapshot.state.environment} items:${snapshot.state.items.length}`,
    );
  }
  const markup = renderToString(React.createElement(Probe));
  assert.match(markup, /env:test items:0/);

  const container = document.createElement("div");
  container.innerHTML = markup;
  document.body.appendChild(container);
  const recoverableErrors: unknown[] = [];
  let root: ReturnType<typeof hydrateRoot> | undefined;
  await act(async () => {
    root = hydrateRoot(container, React.createElement(Probe), {
      onRecoverableError: (error: unknown) => {
        recoverableErrors.push(error);
      },
    });
  });
  assert.deepEqual(recoverableErrors, []);
  await act(async () => {
    // Allow the post-hydration effect that creates the live store to run.
  });
  assert.match(container.textContent ?? "", /env:test items:0/);
  await act(async () => {
    root?.unmount();
  });
  container.remove();
});
