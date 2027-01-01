import "./setup-dom.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { renderToString } from "react-dom/server";
import { NavigationTransitionBoundary } from "../src/transition_boundary.js";
import type { ResolvedNavigationTransition } from "../src/transition.js";

function resolved(id: number): ResolvedNavigationTransition {
  return {
    sequence_id: id,
    kind: { kind: "push" },
    transition: { kind: "slide", direction: { kind: "trailing" }, timing: { kind: "duration", duration_ms: 10, easing: { kind: "linear" } } },
    direction: { kind: "forward" },
  };
}

async function mount(element: React.ReactNode) {
  const container = document.createElement("div");
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () => { root.render(element); });
  return { container, root };
}

const tick = () => new Promise((r) => setTimeout(r, 0));

test("server render does not animate", () => {
  const html = renderToString(createElement(NavigationTransitionBoundary, { resolved: resolved(1) }, "hi"));
  assert.match(html, /hi/);
});

test("disabled boundary does not animate", async () => {
  let calls = 0;
  (HTMLElement.prototype as any).animate = () => { calls += 1; return { finished: Promise.resolve(), cancel() {} }; };
  const { root } = await mount(createElement(NavigationTransitionBoundary, { resolved: resolved(1), enabled: false }, "hi"));
  await tick();
  assert.equal(calls, 0);
  await act(async () => root.unmount());
});

test("view transition path calls startViewTransition and cleans names after finish", async () => {
  let calls = 0;
  let cleanupChecked = false;
  (document as any).startViewTransition = (cb: () => void) => {
    calls += 1;
    cb();
    return { finished: Promise.resolve().then(() => { cleanupChecked = true; }), ready: Promise.resolve(), updateCallbackDone: Promise.resolve() };
  };
  const { container, root } = await mount(createElement(NavigationTransitionBoundary, { resolved: resolved(2) }, "hi"));
  await tick(); await tick();
  assert.equal(calls, 1);
  assert.equal(container.querySelector(".aid-navigation-transition-boundary")?.getAttribute("style") ?? "", "");
  await act(async () => root.unmount());
  delete (document as any).startViewTransition;
});

test("view transition rejection cleans up and leaves destination visible", async () => {
  (document as any).startViewTransition = (cb: () => void) => {
    cb();
    return { finished: Promise.reject(new Error("aborted")), ready: Promise.resolve(), updateCallbackDone: Promise.resolve() };
  };
  const { container, root } = await mount(createElement(NavigationTransitionBoundary, { resolved: resolved(3) }, "dest"));
  await tick(); await tick();
  assert.match(container.textContent ?? "", /dest/);
  await act(async () => root.unmount());
  delete (document as any).startViewTransition;
});

test("fallback path uses element.animate when startViewTransition is missing", async () => {
  delete (document as any).startViewTransition;
  let calls = 0;
  (HTMLElement.prototype as any).animate = () => { calls += 1; return { finished: Promise.resolve(), cancel() {} }; };
  const { root } = await mount(createElement(NavigationTransitionBoundary, { resolved: resolved(4) }, "hi"));
  await tick(); await tick();
  assert.equal(calls, 1);
  await act(async () => root.unmount());
});

test("repeated sequence id does not animate twice", async () => {
  delete (document as any).startViewTransition;
  let calls = 0;
  (HTMLElement.prototype as any).animate = () => { calls += 1; return { finished: Promise.resolve(), cancel() {} }; };
  const { root } = await mount(createElement(NavigationTransitionBoundary, { resolved: resolved(5) }, "hi"));
  await tick();
  await act(async () => { root.render(createElement(NavigationTransitionBoundary, { resolved: resolved(5) }, "hi")); });
  await tick();
  assert.equal(calls, 1);
  await act(async () => root.unmount());
});

test("interruption cancels the previous animation", async () => {
  delete (document as any).startViewTransition;
  let cancels = 0;
  (HTMLElement.prototype as any).animate = () => ({ finished: new Promise(() => {}), cancel() { cancels += 1; } });
  const { root } = await mount(createElement(NavigationTransitionBoundary, { resolved: resolved(6) }, "one"));
  await tick();
  await act(async () => { root.render(createElement(NavigationTransitionBoundary, { resolved: resolved(7) }, "two")); });
  await tick();
  assert.equal(cancels >= 1, true);
  await act(async () => root.unmount());
});

test("reduced motion uses fade keyframes", async () => {
  delete (document as any).startViewTransition;
  let seen: any = null;
  (HTMLElement.prototype as any).animate = (frames: any) => { seen = frames; return { finished: Promise.resolve(), cancel() {} }; };
  const { root } = await mount(createElement(NavigationTransitionBoundary, { resolved: resolved(8), reducedMotion: true }, "hi"));
  await tick(); await tick();
  assert.ok(seen);
  assert.equal("transform" in seen[0], false);
  await act(async () => root.unmount());
});

test("diagnostics disabled does not observe frames; enabled reports counts", async () => {
  delete (document as any).startViewTransition;
  (HTMLElement.prototype as any).animate = () => ({ finished: Promise.resolve(), cancel() {} });
  let reports: any[] = [];
  const { root } = await mount(createElement(NavigationTransitionBoundary, { resolved: resolved(9), diagnostics: false, onDiagnostics: (r) => reports.push(r) }, "hi"));
  await tick(); await tick();
  assert.equal(reports.length, 0);
  await act(async () => root.unmount());

  reports = [];
  const second = await mount(createElement(NavigationTransitionBoundary, { resolved: resolved(10), diagnostics: true, onDiagnostics: (r) => reports.push(r) }, "hi"));
  await tick(); await tick();
  assert.equal(reports.length, 1);
  assert.equal(typeof reports[0].frameCount, "number");
  await act(async () => second.root.unmount());
});
