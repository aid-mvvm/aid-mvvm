 // Tests for Next.js App Router navigation synchronization against generated sample bindings.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
import React, { useState } from "react";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { renderToString } from "react-dom/server";
import { hydrateRoot } from "react-dom/client";
import { ClientCoreStore } from "@aid-mvvm/react";
import { AppRouterNavigationBoundary } from "../src/boundary.tsx";
import { hrefFromSerializedRoute } from "../src/href.ts";
import type { AppRouterAdapter } from "../src/adapter.ts";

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

function initialSnapshot(): any {
  return new SampleApp(validConfig()).snapshot();
}

class FakeAdapter implements AppRouterAdapter {
  href: string;
  pushes: string[] = [];
  replaces: string[] = [];
  backCalls = 0;
  private history: string[];
  private listeners = new Set<() => void>();

  constructor(initialHref = "/home") {
    this.href = initialHref;
    this.history = [initialHref];
  }

  push(href: string) {
    this.pushes.push(href);
    this.history.push(href);
    this.href = href;
    this.notify();
  }

  replace(href: string) {
    this.replaces.push(href);
    if (this.history.length > 0) {
      this.history[this.history.length - 1] = href;
    } else {
      this.history.push(href);
    }
    this.href = href;
    this.notify();
  }

  back() {
    this.backCalls += 1;
    if (this.history.length > 1) {
      this.history.pop();
      this.href = this.history[this.history.length - 1];
    }
    this.notify();
  }

  subscribe(callback: () => void) {
    this.listeners.add(callback);
    return () => {
      this.listeners.delete(callback);
    };
  }

  simulateBrowserNavigate(href: string) {
    this.href = href;
    this.notify();
  }

  simulateBrowserBack() {
    if (this.history.length > 1) {
      this.history.pop();
      this.href = this.history[this.history.length - 1];
    }
    this.notify();
  }

  simulateBrowserForward(href: string) {
    this.history.push(href);
    this.href = href;
    this.notify();
  }

  private notify() {
    for (const listener of [...this.listeners]) listener();
  }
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
    rerender(next: React.ReactElement) {
      act(() => {
        root?.render(next);
      });
    },
    unmount() {
      act(() => {
        root?.unmount();
      });
      container.remove();
    },
  };
}

function boundaryElement(store: any, adapter: FakeAdapter, initial: any) {
  return React.createElement(AppRouterNavigationBoundary as any, {
    store,
    initialSnapshot: initial,
    adapter,
  }, ({ href, navigation }: any) =>
    React.createElement("div", null, `href:${href} route:${navigation.current_route.kind}`),
  );
}

test("hrefFromSerializedRoute encodes params and preserves order", () => {
  assert.equal(
    hrefFromSerializedRoute({ path: "/items/detail", params: [{ key: "id", value: "1" }, { key: "q", value: "a b&c" }] }),
    "/items/detail?id=1&q=a%20b%26c",
  );
  assert.equal(hrefFromSerializedRoute({ path: "/", params: [] }), "/");
});

test("renders navigation state and pushes on in-app navigation", async () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  const adapter = new FakeAdapter("/home");
  const initial = initialSnapshot();
  const { container, unmount } = render(boundaryElement(store, adapter, initial));
  assert.equal(container.textContent, "href:/home route:home");
  await act(async () => {
    store.dispatch({ kind: "navigate", action: { kind: "push", route: { kind: "item_detail", item_id: "1" } } });
  });
  assert.equal(container.textContent, "href:/items/detail?id=1 route:item_detail");
  assert.ok(adapter.pushes.includes("/items/detail?id=1") || adapter.replaces.includes("/items/detail?id=1"));
  unmount();
});

test("deep link dispatches open_deep_link and renders detail without looping", async () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  const adapter = new FakeAdapter("/home");
  const initial = initialSnapshot();
  const { container, unmount } = render(boundaryElement(store, adapter, initial));
  const pushesBefore = adapter.pushes.length;
  const replacesBefore = adapter.replaces.length;
  await act(async () => {
    adapter.simulateBrowserNavigate("/items/detail?id=1");
  });
  assert.equal(container.textContent, "href:/items/detail?id=1 route:item_detail");
  assert.equal(adapter.pushes.length, pushesBefore);
  assert.equal(adapter.replaces.length, replacesBefore);
  unmount();
});

test("browser back and forward dispatch URL events and render matching navigation", async () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  const adapter = new FakeAdapter("/home");
  const initial = initialSnapshot();
  const { container, unmount } = render(boundaryElement(store, adapter, initial));
  await act(async () => {
    store.dispatch({ kind: "navigate", action: { kind: "push", route: { kind: "item_detail", item_id: "1" } } });
  });
  assert.equal(container.textContent, "href:/items/detail?id=1 route:item_detail");
  await act(async () => {
    adapter.simulateBrowserBack();
  });
  assert.equal(container.textContent, "href:/home route:home");
  await act(async () => {
    adapter.simulateBrowserForward("/items/detail?id=1");
  });
  assert.equal(container.textContent, "href:/items/detail?id=1 route:item_detail");
  unmount();
});

test("server rendering renders initial snapshot and hydrates without mismatch", async () => {
  const initial = initialSnapshot();
  const adapter = new FakeAdapter("/home");
  function Probe() {
    const [store] = useState<any>(null);
    return React.createElement(AppRouterNavigationBoundary as any, {
      store,
      initialSnapshot: initial,
      adapter,
    }, ({ href, navigation }: any) =>
      React.createElement("div", null, `href:${href} route:${navigation.current_route.kind}`),
    );
  }
  const markup = renderToString(React.createElement(Probe));
  assert.match(markup, /href:\/home route:home/);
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
  assert.match(container.textContent ?? "", /href:\/home route:home/);
  await act(async () => {
    root?.unmount();
  });
  container.remove();
});

test("rejected deep link returns typed error and restores URL with replace", async () => {
  const store = new ClientCoreStore(new SampleApp(validConfig()));
  const adapter = new FakeAdapter("/home");
  const initial = initialSnapshot();
  let capturedError: any;
  const { container, unmount } = render(
    React.createElement(AppRouterNavigationBoundary as any, {
      store,
      initialSnapshot: initial,
      adapter,
    }, ({ href, navigation, error }: any) => {
      capturedError = error;
      return React.createElement("div", null, `href:${href} route:${navigation.current_route.kind} error:${error ? error.kind : "none"}`);
    }),
  );
  await act(async () => {
    adapter.simulateBrowserNavigate("/does-not-exist");
  });
  assert.equal(container.textContent, "href:/home route:home error:domain");
  assert.equal(capturedError.kind, "domain");
  assert.ok(adapter.replaces.includes("/home"));
  assert.equal(adapter.href, "/home");
  unmount();
});
