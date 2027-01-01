// Node.js tests for the generated WASM/TypeScript bindings of SampleApp.
// Mirrors the native UniFFI facade behavior tests for configuration,
// loading, navigation, observers, re-entrant dispatch, and closing.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

const bindingsDir =
  process.env.WASM_BINDINGS_DIR ||
  path.resolve(__dirname, "../../generated/wasm");
const bindingsPath = path.join(bindingsDir, "sample_client_core.js");
if (!fs.existsSync(bindingsPath)) {
  throw new Error(
    `Generated WASM bindings not found at ${bindingsPath}. ` +
      "Build them first with samples/sample-client-core/scripts/build-wasm-bindings.sh --target nodejs.",
  );
}
const { SampleApp, resolveNavigationTransitionReducedMotion } = require(bindingsPath);

function validConfig() {
  return { api_base_url: "https://example.test", environment: "test", max_items: 10 };
}

function invalidConfig() {
  return { api_base_url: "   ", environment: "test", max_items: 10 };
}

function catalogItem(id, title) {
  return { id, title, completed: false };
}

function fetchEffectId(outcome) {
  const effect = outcome.effects.find((e) => e.kind === "fetch_items");
  assert.ok(effect, "expected a fetch_items effect");
  return effect.effect_id;
}

function trackSelectionCount(outcome) {
  return outcome.effects.filter((e) => e.kind === "track_selection").length;
}

function loadItemsViaEffectResult(app, items) {
  const outcome = app.dispatch({ kind: "load_items" });
  const effectId = fetchEffectId(outcome);
  return app.submitEffectResult(effectId, { kind: "items_loaded", items });
}

function assertThrowsKind(fn, kind, check) {
  assert.throws(fn, (err) => {
    assert.equal(err.kind, kind, `expected error kind ${kind}, got ${JSON.stringify(err)}`);
    if (check) check(err);
    return true;
  });
}

test("creates an app with a valid config and reports it", () => {
  const config = validConfig();
  const app = new SampleApp(config);
  assert.deepEqual(app.config(), config);
  assert.equal(app.snapshot().state.loading, false);
});

test("rejects an invalid config with an invalid_config error", () => {
  assertThrowsKind(() => new SampleApp(invalidConfig()), "invalid_config", (err) => {
    assert.equal(typeof err.message, "string");
    assert.ok(err.message.length > 0);
  });
});

test("loads items through an API response", () => {
  const app = new SampleApp(validConfig());
  const outcome = app.dispatch({ kind: "load_items" });
  assert.equal(outcome.snapshot.state.loading, true);
  const effectId = fetchEffectId(outcome);
  assert.ok(app.activeEffectIds().some((id) => id.value === effectId.value));

  const items = [catalogItem("1", "One")];
  const result = app.submitApiResponse(effectId, {
    effect_id: effectId,
    status: 200,
    headers: [],
    body: Array.from(Buffer.from(JSON.stringify(items))),
  });
  assert.equal(result.snapshot.state.items.length, 1);
  assert.equal(result.snapshot.state.items[0].id, "1");
  assert.equal(result.snapshot.state.items[0].completed, false);
  assert.equal(result.snapshot.state.loading, false);
  assert.deepEqual(app.activeEffectIds(), []);
});

test("loads items through a submitted effect result", () => {
  const app = new SampleApp(validConfig());
  const outcome = loadItemsViaEffectResult(app, [
    catalogItem("1", "One"),
    catalogItem("2", "Two"),
  ]);
  assert.equal(outcome.snapshot.state.items.length, 2);
  assert.equal(outcome.snapshot.state.items[1].title, "Two");
  assert.equal(outcome.snapshot.state.loading, false);
});

test("ignores an API response with a mismatched effect id", () => {
  const app = new SampleApp(validConfig());
  const outcome = app.dispatch({ kind: "load_items" });
  const effectId = fetchEffectId(outcome);
  const result = app.submitApiResponse(effectId, {
    effect_id: { value: "mismatched" },
    status: 200,
    headers: [],
    body: Array.from(Buffer.from(JSON.stringify([catalogItem("1", "One")]))),
  });
  assert.equal(result.ignored, true);
  assert.equal(result.snapshot.state.items.length, 0);
  assert.ok(app.activeEffectIds().some((id) => id.value === effectId.value));
});

test("selecting an item emits a track_selection effect and reports active effect ids", () => {
  const app = new SampleApp(validConfig());
  const loading = app.dispatch({ kind: "load_items" });
  const effectId = fetchEffectId(loading);
  assert.ok(app.activeEffectIds().some((id) => id.value === effectId.value));
  app.submitEffectResult(effectId, {
    kind: "items_loaded",
    items: [catalogItem("1", "One")],
  });

  const outcome = app.dispatch({ kind: "select_item", item_id: "1" });
  assert.equal(trackSelectionCount(outcome), 1);
  assert.equal(outcome.snapshot.state.selected_item_id, "1");
  const trackEffect = outcome.effects.find((e) => e.kind === "track_selection");
  assert.ok(trackEffect, "expected a track_selection effect");
  assert.ok(
    app.activeEffectIds().some((id) => id.value === trackEffect.effect_id.value),
    "expected the track_selection effect to be reported as active",
  );
});

test("rejects empty and unknown item ids with typed errors", () => {
  const app = new SampleApp(validConfig());
  loadItemsViaEffectResult(app, [catalogItem("1", "One")]);
  assertThrowsKind(
    () => app.dispatch({ kind: "select_item", item_id: "   " }),
    "empty_item_id",
  );
  assertThrowsKind(
    () => app.dispatch({ kind: "select_item", item_id: "missing" }),
    "item_not_found",
    (err) => assert.equal(err.item_id, "missing"),
  );
});

test("navigation push and pop update navigation state", () => {
  const app = new SampleApp(validConfig());
  loadItemsViaEffectResult(app, [catalogItem("1", "One")]);
  const initialRoute = app.navigationState().current_route;

  const pushed = app.dispatch({
    kind: "navigate",
    action: { kind: "push", route: { kind: "settings" } },
  });
  assert.deepEqual(pushed.snapshot.state.navigation.current_route, { kind: "settings" });
  assert.deepEqual(app.navigationState().current_route, { kind: "settings" });

  const popped = app.dispatch({ kind: "navigate", action: { kind: "pop" } });
  assert.notDeepEqual(popped.snapshot.state.navigation.current_route, { kind: "settings" });
  assert.deepEqual(app.navigationState().current_route, initialRoute);
});

test("popping the root route throws a router cannot_pop_root error", () => {
  const app = new SampleApp(validConfig());
  assertThrowsKind(
    () => app.dispatch({ kind: "navigate", action: { kind: "pop" } }),
    "router",
    (err) => assert.equal(err.source.kind, "cannot_pop_root"),
  );
});

test("opens a valid deep link", () => {
  const app = new SampleApp(validConfig());
  loadItemsViaEffectResult(app, [catalogItem("1", "One")]);
  const outcome = app.dispatch({
    kind: "open_deep_link",
    url: "https://example.com/items/detail?id=1",
  });
  assert.equal(outcome.snapshot.state.navigation.current_route.kind, "item_detail");
  assert.equal(outcome.snapshot.state.navigation.current_route.item_id, "1");
});

test("rejects an unknown or malformed deep link with a deep_link error", () => {
  const app = new SampleApp(validConfig());
  assertThrowsKind(
    () => app.dispatch({ kind: "open_deep_link", url: "not a valid deep link" }),
    "deep_link",
    (err) => assert.ok(err.source && typeof err.source.kind === "string"),
  );
});

test("rejects a malformed event with an invalid_argument error", () => {
  const app = new SampleApp(validConfig());
  assertThrowsKind(() => app.dispatch("bad"), "invalid_argument", (err) => {
    assert.equal(typeof err.message, "string");
  });
});

test("observer receives snapshots and stops after removal", () => {
  const app = new SampleApp(validConfig());
  loadItemsViaEffectResult(app, [catalogItem("1", "One"), catalogItem("2", "Two")]);
  const snapshots = [];
  const id = app.addObserver((snapshot) => snapshots.push(snapshot));
  app.dispatch({ kind: "select_item", item_id: "1" });
  assert.equal(snapshots.length, 1);
  assert.equal(snapshots[0].state.selected_item_id, "1");
  assert.equal(app.removeObserver(id), true);
  assert.equal(app.removeObserver(id), false);
  app.dispatch({ kind: "select_item", item_id: "2" });
  assert.equal(snapshots.length, 1);
});

test("surfaces an observer callback exception asynchronously without breaking dispatch", () => {
  // Run in a child process: node:test intercepts uncaughtException and
  // fails the test even when a user listener is installed, whereas a
  // plain process with an uncaughtException listener observes the
  // queueMicrotask rethrow without crashing.
  const script = [
    `const { SampleApp } = require(${JSON.stringify(bindingsPath)});`,
    `const app = new SampleApp({ api_base_url: "https://example.test", environment: "test", max_items: 10 });`,
    `const thrown = new Error("observer boom");`,
    `const caught = [];`,
    `const secondSnapshots = [];`,
    `app.addObserver(() => { throw thrown; });`,
    `app.addObserver((snapshot) => secondSnapshots.push(snapshot));`,
    `process.on("uncaughtException", (error) => caught.push(error));`,
    `const outcome = app.dispatch({ kind: "load_items" });`,
    `if (outcome.snapshot.state.loading !== true) process.exit(2);`,
    `if (secondSnapshots.length !== 1) process.exit(3);`,
    `setImmediate(() => {`,
    `  if (!caught.includes(thrown)) process.exit(4);`,
    `  process.exit(0);`,
    `});`,
  ].join("\n");
  const result = spawnSync(process.execPath, ["-e", script], {
    encoding: "utf8",
    env: process.env,
  });
  assert.equal(
    result.status,
    0,
    `child process failed (status=${result.status}): ${result.stdout} ${result.stderr}`,
  );
});

test("re-entrant dispatch from an observer is queued and the outer outcome combines effects", () => {
  const app = new SampleApp(validConfig());
  loadItemsViaEffectResult(app, [catalogItem("first", "First"), catalogItem("second", "Second")]);
  let triggered = false;
  let nestedOutcome;
  app.addObserver((snapshot) => {
    if (snapshot.state.selected_item_id === "first" && !triggered) {
      triggered = true;
      nestedOutcome = app.dispatch({ kind: "select_item", item_id: "second" });
    }
  });

  const outer = app.dispatch({ kind: "select_item", item_id: "first" });
  assert.equal(outer.queued, false);
  assert.equal(trackSelectionCount(outer), 2);
  assert.equal(outer.snapshot.state.selected_item_id, "second");
  assert.equal(app.snapshot().state.selected_item_id, "second");
  assert.ok(nestedOutcome, "expected nested outcome recorded by observer");
  assert.equal(nestedOutcome.queued, true);
  assert.deepEqual(nestedOutcome.effects, []);
});

test("close cancels active effects and marks the snapshot closed", () => {
  const app = new SampleApp(validConfig());
  const outcome = app.dispatch({ kind: "load_items" });
  const effectId = fetchEffectId(outcome);
  assert.ok(app.activeEffectIds().some((id) => id.value === effectId.value));

  const cancelled = app.close();
  assert.ok(Array.isArray(cancelled) && cancelled.length > 0);
  assert.deepEqual(app.activeEffectIds(), []);
  assert.equal(app.snapshot().closed, true);
});

test("navigation exposes last_transition with increasing sequence_id", () => {
  const app = new SampleApp(validConfig());
  loadItemsViaEffectResult(app, [catalogItem("1", "One")]);
  const pushed = app.dispatch({ kind: "navigate", action: { kind: "push", route: { kind: "settings" } } });
  const first = pushed.snapshot.state.navigation.last_transition;
  assert.ok(first, "expected last_transition after push");
  assert.equal(first.kind.kind, "push");
  assert.equal(first.direction.kind, "forward");
  assert.equal(app.navigationState().last_transition.sequence_id, first.sequence_id);
  const popped = app.dispatch({ kind: "navigate", action: { kind: "pop" } });
  assert.ok(popped.snapshot.state.navigation.last_transition.sequence_id > first.sequence_id);
});

test("present_modal records last_transition for sheet, configured_sheet, popover and alert", () => {
  const app = new SampleApp(validConfig());
  loadItemsViaEffectResult(app, [catalogItem("1", "One")]);
  const presentations = [
    { kind: "sheet" },
    { kind: "configured_sheet", detents: [{ kind: "medium" }], interactive_dismiss: true },
    { kind: "popover", anchor_key: "anchor-1", adaptive_fallback: { kind: "sheet" } },
    { kind: "alert" },
  ];
  let previous = 0;
  for (const presentation of presentations) {
    const outcome = app.dispatch({
      kind: "navigate",
      action: { kind: "present_modal", route: { kind: "help_modal" }, presentation },
    });
    const last = outcome.snapshot.state.navigation.last_transition;
    assert.equal(last.kind.kind, "present_modal");
    assert.deepEqual(last.modal_presentation, presentation);
    assert.ok(last.sequence_id > previous, "sequence_id should increase");
    previous = last.sequence_id;
    app.dispatch({ kind: "navigate", action: { kind: "dismiss_modal" } });
  }
});

test("dismiss_modal and reset record last_transition", () => {
  const app = new SampleApp(validConfig());
  loadItemsViaEffectResult(app, [catalogItem("1", "One")]);
  app.dispatch({ kind: "navigate", action: { kind: "present_modal", route: { kind: "help_modal" }, presentation: { kind: "sheet" } } });
  const dismissed = app.dispatch({ kind: "navigate", action: { kind: "dismiss_modal" } });
  assert.equal(dismissed.snapshot.state.navigation.last_transition.kind.kind, "dismiss_modal");

  // After dismiss_modal the stack is already the single-route root [Home],
  // so resetting to { kind: "home" } is a no-op and does not emit a new
  // transition or advance sequence_id.
  const noopReset = app.dispatch({ kind: "navigate", action: { kind: "reset", root: { kind: "home" } } });
  assert.equal(noopReset.snapshot.state.navigation.last_transition.kind.kind, "dismiss_modal");
  assert.equal(
    noopReset.snapshot.state.navigation.last_transition.sequence_id,
    dismissed.snapshot.state.navigation.last_transition.sequence_id,
  );

  // Push a different route first so resetting to { kind: "home" } actually
  // changes state and emits a reset transition.
  app.dispatch({ kind: "navigate", action: { kind: "push", route: { kind: "settings" } } });
  const reset = app.dispatch({ kind: "navigate", action: { kind: "reset", root: { kind: "home" } } });
  assert.equal(reset.snapshot.state.navigation.last_transition.kind.kind, "reset");
  assert.equal(reset.snapshot.state.navigation.last_transition.transition.kind, "fade");
  assert.ok(reset.snapshot.state.navigation.last_transition.sequence_id > dismissed.snapshot.state.navigation.last_transition.sequence_id);
});

test("open_deep_link records last_transition as deep_link with none transition", () => {
  const app = new SampleApp(validConfig());
  loadItemsViaEffectResult(app, [catalogItem("1", "One")]);
  const outcome = app.dispatch({ kind: "open_deep_link", url: "https://example.com/items/detail?id=1" });
  const last = outcome.snapshot.state.navigation.last_transition;
  assert.equal(last.kind.kind, "deep_link");
  assert.deepEqual(last.transition, { kind: "none" });
  assert.equal(last.direction.kind, "neutral");
});

test("resolveNavigationTransitionReducedMotion caps non-none transitions and leaves none unchanged", () => {
  const resolved = {
    sequence_id: 1,
    kind: { kind: "push" },
    transition: { kind: "slide", direction: { kind: "leading" }, timing: { kind: "duration", duration_ms: 500, easing: { kind: "ease_in_out" } } },
    direction: { kind: "forward" },
    modal_presentation: null,
  };
  const reduced = resolveNavigationTransitionReducedMotion(resolved, true);
  assert.equal(reduced.transition.kind, "fade");
  assert.ok(reduced.transition.timing.duration_ms <= 150);
  const unchanged = resolveNavigationTransitionReducedMotion({ ...resolved, transition: { kind: "none" } }, true);
  assert.deepEqual(unchanged.transition, { kind: "none" });
  assert.deepEqual(resolveNavigationTransitionReducedMotion(resolved, false).transition, resolved.transition);
});

test("generated type declarations declare SampleApp and the queued field", () => {
  const declarations = fs.readFileSync(
    path.join(bindingsDir, "sample_client_core.d.ts"),
    "utf8",
  );
  assert.ok(declarations.includes("export class SampleApp"));
  assert.ok(declarations.includes("queued"));
  assert.ok(declarations.includes("export type SampleError ="));
  assert.ok(declarations.includes("activeEffectIds(): EffectId[];"));
  assert.ok(declarations.includes("close(): CancelEffect[];"));
  assert.ok(declarations.includes("addObserver(callback: (snapshot: AppSnapshot) => void): ObserverId;"));
});
