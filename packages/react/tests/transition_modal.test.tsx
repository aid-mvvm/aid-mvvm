import "./setup-dom.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import {
  TransitionSheet,
  TransitionFullScreenModal,
  TransitionPopover,
  TransitionAlertDialog,
  detentHeightPx,
} from "../src/transition_modal.js";

function ensureMatchMedia(matches = false) {
  (globalThis as any).matchMedia = (query: string) => ({
    matches,
    media: query,
    onchange: null,
    addListener() {},
    removeListener() {},
    addEventListener() {},
    removeEventListener() {},
    dispatchEvent: () => false,
  });
  if (typeof window !== "undefined") (window as any).matchMedia = (globalThis as any).matchMedia;
}

async function mount(element: React.ReactNode) {
  const container = document.createElement("div");
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () => { root.render(element); });
  return { container, root };
}
const tick = () => new Promise((r) => setTimeout(r, 0));
async function unmount(root: any) { await act(async () => root.unmount()); }

function keydown(target: EventTarget, key: string, shiftKey = false) {
  target.dispatchEvent(new KeyboardEvent("keydown", { key, shiftKey, bubbles: true, cancelable: true }));
}
function click(target: Element) {
  target.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}
function mouse(target: Element, type: string, clientY: number) {
  target.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true, clientY } as any));
}

test("detentHeightPx computes medium, large, fraction and fixed_height", () => {
  assert.equal(detentHeightPx({ kind: "medium" }, 800), 400);
  assert.equal(detentHeightPx({ kind: "large" }, 800), 720);
  assert.equal(detentHeightPx({ kind: "fraction", basis_points: 2500 }, 800), 200);
  assert.equal(detentHeightPx({ kind: "fixed_height", points: 123 }, 800), 123);
});

test("sheet renders dialog, initial detent, and dismisses on Escape", async () => {
  ensureMatchMedia(false);
  // The 400px assertion assumes an 800px viewport (medium = 50%).
  // jsdom defaults to 768px, so pin the viewport the assertion is based on.
  (window as any).innerHeight = 800;
  let dismissed = 0;
  const { container, root } = await mount(createElement(TransitionSheet, { open: true, onDismiss: () => { dismissed += 1; }, ariaLabel: "Sheet" }, createElement("button", null, "OK")));
  await tick();
  const sheet = container.querySelector('[data-testid="transition-sheet"]');
  assert.ok(sheet);
  assert.equal(sheet?.getAttribute("role"), "dialog");
  assert.equal(sheet?.getAttribute("aria-modal"), "true");
  assert.match(sheet?.getAttribute("style") ?? "", /400px/);
  keydown(document, "Escape");
  assert.equal(dismissed, 1);
  await unmount(root);
});

test("sheet outside click dismisses only when interactiveDismiss", async () => {
  ensureMatchMedia(false);
  let dismissed = 0;
  const first = await mount(createElement(TransitionSheet, { open: true, onDismiss: () => { dismissed += 1; }, interactiveDismiss: true, ariaLabel: "S" }, "hi"));
  await tick();
  click(first.container.querySelector('[data-testid="transition-modal-backdrop"]')!);
  assert.equal(dismissed, 1);
  await unmount(first.root);

  const second = await mount(createElement(TransitionSheet, { open: true, onDismiss: () => { dismissed += 1; }, interactiveDismiss: false, ariaLabel: "S" }, "hi"));
  await tick();
  click(second.container.querySelector('[data-testid="transition-modal-backdrop"]')!);
  assert.equal(dismissed, 1);
  await unmount(second.root);
});

test("sheet drag past smallest detent dismisses when interactive, snaps otherwise", async () => {
  ensureMatchMedia(false);
  let dismissed = 0;
  const { container, root } = await mount(createElement(TransitionSheet, { open: true, onDismiss: () => { dismissed += 1; }, interactiveDismiss: true, ariaLabel: "S" }, "hi"));
  await tick();
  const handle = container.querySelector('[data-testid="transition-sheet-handle"]')!;
  mouse(handle, "mousedown", 100);
  mouse(handle, "mousemove", 400);
  mouse(handle, "mouseup", 400);
  assert.equal(dismissed, 1);
  await unmount(root);

  dismissed = 0;
  const second = await mount(createElement(TransitionSheet, { open: true, onDismiss: () => { dismissed += 1; }, interactiveDismiss: false, ariaLabel: "S" }, "hi"));
  await tick();
  const handle2 = second.container.querySelector('[data-testid="transition-sheet-handle"]')!;
  mouse(handle2, "mousedown", 100);
  mouse(handle2, "mousemove", 400);
  mouse(handle2, "mouseup", 400);
  assert.equal(dismissed, 0);
  await unmount(second.root);
});

test("full screen does not dismiss on outside click but dismisses on Escape", async () => {
  ensureMatchMedia(false);
  let dismissed = 0;
  const { container, root } = await mount(createElement(TransitionFullScreenModal, { open: true, onDismiss: () => { dismissed += 1; }, ariaLabel: "Full" }, createElement("button", null, "Close")));
  await tick();
  assert.equal(container.querySelector('[data-testid="transition-full-screen-modal"]')?.getAttribute("role"), "dialog");
  click(container.querySelector('[data-testid="transition-modal-backdrop"]')!);
  assert.equal(dismissed, 0);
  keydown(document, "Escape");
  assert.equal(dismissed, 1);
  await unmount(root);
});

test("alert dialog uses alertdialog, no outside dismissal, Escape dismisses", async () => {
  ensureMatchMedia(false);
  let dismissed = 0;
  const { container, root } = await mount(createElement(TransitionAlertDialog, { open: true, onDismiss: () => { dismissed += 1; }, ariaLabel: "Alert" }, createElement("button", null, "OK")));
  await tick();
  assert.equal(container.querySelector('[data-testid="transition-alert-dialog"]')?.getAttribute("role"), "alertdialog");
  click(container.querySelector('[data-testid="transition-modal-backdrop"]')!);
  assert.equal(dismissed, 0);
  keydown(document, "Escape");
  assert.equal(dismissed, 1);
  await unmount(root);
});

test("popover renders anchored, dismisses on outside click and Escape", async () => {
  ensureMatchMedia(false);
  const anchor = document.createElement("button");
  anchor.setAttribute("data-aid-anchor", "menu-anchor");
  anchor.textContent = "Anchor";
  document.body.appendChild(anchor);
  let dismissed = 0;
  const { container, root } = await mount(createElement(TransitionPopover, { open: true, onDismiss: () => { dismissed += 1; }, anchorKey: "menu-anchor", ariaLabel: "Pop" }, createElement("button", null, "Item")));
  await tick();
  assert.ok(container.querySelector('[data-testid="transition-popover"]'));
  click(container.querySelector('[data-testid="transition-modal-backdrop"]')!);
  assert.equal(dismissed, 1);
  keydown(document, "Escape");
  assert.equal(dismissed, 2);
  await unmount(root);
  anchor.remove();
});

test("popover missing anchor falls back to sheet, full_screen and alert", async () => {
  ensureMatchMedia(false);
  const sheet = await mount(createElement(TransitionPopover, { open: true, onDismiss: () => {}, anchorKey: "missing-1", adaptiveFallback: "sheet", ariaLabel: "P" }, "hi"));
  await tick();
  assert.ok(sheet.container.querySelector('[data-testid="transition-sheet"]'));
  await unmount(sheet.root);

  const full = await mount(createElement(TransitionPopover, { open: true, onDismiss: () => {}, anchorKey: "missing-2", adaptiveFallback: "full_screen", ariaLabel: "P" }, "hi"));
  await tick();
  assert.ok(full.container.querySelector('[data-testid="transition-full-screen-modal"]'));
  await unmount(full.root);

  const alert = await mount(createElement(TransitionPopover, { open: true, onDismiss: () => {}, anchorKey: "missing-3", adaptiveFallback: "alert", ariaLabel: "P" }, "hi"));
  await tick();
  assert.ok(alert.container.querySelector('[data-testid="transition-alert-dialog"]'));
  await unmount(alert.root);
});

test("focus trap keeps Tab inside and restores focus on close", async () => {
  ensureMatchMedia(false);
  const external = document.createElement("button");
  external.textContent = "External";
  document.body.appendChild(external);
  external.focus();
  assert.equal(document.activeElement, external);
  const { container, root } = await mount(createElement(TransitionSheet, { open: true, onDismiss: () => {}, ariaLabel: "S" },
    createElement("button", null, "First"), createElement("button", null, "Second")));
  await tick();
  const sheet = container.querySelector('[data-testid="transition-sheet"]')!;
  assert.ok(sheet.contains(document.activeElement));
  const first = sheet.querySelectorAll("button")[0] as HTMLElement;
  first.focus();
  keydown(document, "Tab");
  // Tab from first should move to next focusable inside, not leave modal.
  assert.ok(sheet.contains(document.activeElement));
  const last = sheet.querySelectorAll("button")[sheet.querySelectorAll("button").length - 1] as HTMLElement;
  last.focus();
  keydown(document, "Tab");
  assert.ok(sheet.contains(document.activeElement));
  await act(async () => { root.render(createElement(TransitionSheet, { open: false, onDismiss: () => {}, ariaLabel: "S" }, "hi")); });
  await tick();
  assert.equal(document.activeElement, external);
  await unmount(root);
  external.remove();
});

test("reduced motion skips transform transition", async () => {
  ensureMatchMedia(true);
  const { container, root } = await mount(createElement(TransitionSheet, { open: true, onDismiss: () => {}, ariaLabel: "S" }, "hi"));
  await tick();
  const style = container.querySelector('[data-testid="transition-sheet"]')?.getAttribute("style") ?? "";
  assert.equal(/transform/.test(style), false);
  await unmount(root);
  ensureMatchMedia(false);
});
