import test from "node:test";
import assert from "node:assert/strict";
import { attachSwipeBack } from "../src/swipe_back.js";

type Handler = (event: any) => void;

function fakeElement() {
  const handlers = new Map<string, Set<Handler>>();
  return {
    handlers,
    addEventListener(type: string, handler: Handler) {
      if (!handlers.has(type)) handlers.set(type, new Set());
      handlers.get(type)!.add(handler);
    },
    removeEventListener(type: string, handler: Handler) {
      handlers.get(type)?.delete(handler);
    },
    dispatch(type: string, event: any) {
      for (const handler of [...(handlers.get(type) ?? [])]) handler(event);
    },
  };
}

function touch(x: number, y = 100, extra: any = {}) {
  return { pointerType: "touch", clientX: x, clientY: y, defaultPrevented: false, ...extra };
}

test("swipe ignores edge starts", () => {
  const el = fakeElement();
  let calls = 0;
  const detach = attachSwipeBack(el as any, { onSwipeBack: () => { calls += 1; } });
  el.dispatch("pointerdown", touch(10, 100));
  el.dispatch("pointerup", touch(100, 100));
  el.dispatch("pointerdown", touch(1010, 100));
  el.dispatch("pointerup", touch(900, 100));
  assert.equal(calls, 0);
  detach();
});

test("swipe ignores mouse pointers", () => {
  const el = fakeElement();
  let calls = 0;
  const detach = attachSwipeBack(el as any, { onSwipeBack: () => { calls += 1; } });
  el.dispatch("pointerdown", touch(100, 100, { pointerType: "mouse" }));
  el.dispatch("pointerup", touch(200, 100, { pointerType: "mouse" }));
  assert.equal(calls, 0);
  detach();
});

test("swipe calls onSwipeBack for a qualifying touch swipe", () => {
  const el = fakeElement();
  let calls = 0;
  const detach = attachSwipeBack(el as any, { onSwipeBack: () => { calls += 1; } });
  el.dispatch("pointerdown", touch(100, 100));
  el.dispatch("pointerup", touch(180, 110));
  assert.equal(calls, 1);
  // Too short and too vertical do not qualify.
  el.dispatch("pointerdown", touch(100, 100));
  el.dispatch("pointerup", touch(140, 100));
  el.dispatch("pointerdown", touch(100, 100));
  el.dispatch("pointerup", touch(180, 200));
  assert.equal(calls, 1);
  detach();
});

test("swipe respects RTL", () => {
  const el = fakeElement();
  let calls = 0;
  const detach = attachSwipeBack(el as any, { rtl: true, onSwipeBack: () => { calls += 1; } });
  el.dispatch("pointerdown", touch(200, 100));
  el.dispatch("pointerup", touch(120, 100));
  assert.equal(calls, 1);
  el.dispatch("pointerdown", touch(100, 100));
  el.dispatch("pointerup", touch(180, 100));
  assert.equal(calls, 1);
  detach();
});

test("swipe detaches listeners", () => {
  const el = fakeElement();
  let calls = 0;
  const detach = attachSwipeBack(el as any, { onSwipeBack: () => { calls += 1; } });
  detach();
  assert.equal(el.handlers.get("pointerdown")?.size ?? 0, 0);
  assert.equal(el.handlers.get("pointerup")?.size ?? 0, 0);
  el.dispatch("pointerdown", touch(100, 100));
  el.dispatch("pointerup", touch(200, 100));
  assert.equal(calls, 0);
});

test("swipe does nothing when clientRendered is false or disabled", () => {
  const el = fakeElement();
  const detach1 = attachSwipeBack(el as any, { clientRendered: false, onSwipeBack: () => assert.fail("called") });
  assert.equal(el.handlers.size, 0);
  detach1();
  const detach2 = attachSwipeBack(el as any, { enabled: false, onSwipeBack: () => assert.fail("called") });
  assert.equal(el.handlers.size, 0);
  detach2();
});
