// Node.js tests for the generated WASM/TypeScript bindings of ItemsApp.
// Mirrors the native UniFFI facade behavior tests for configuration,
// loading, navigation, observers, stale effect results, and closing.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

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
const { ItemsApp } = require(bindingsPath);

function validConfig() {
  return { api_base_url: "https://example.test", environment: "test", max_items: 10 };
}

function invalidConfig() {
  return { api_base_url: "   ", environment: "test", max_items: 10 };
}

function itemSummary(id, title) {
  return { id, title, subtitle: `${title} subtitle` };
}

function itemDetail(id, title) {
  return { id, title, subtitle: `${title} subtitle`, body: `${title} body` };
}

function findEffect(outcome, kind) {
  const effect = outcome.effects.find((e) => e.kind === kind);
  assert.ok(effect, `expected a ${kind} effect`);
  return effect;
}

function fetchListEffectId(outcome) {
  return findEffect(outcome, "fetch_list").effect_id;
}

function fetchDetailEffectId(outcome) {
  return findEffect(outcome, "fetch_detail").effect_id;
}

function assertRequest(effect, method, path) {
  const request = effect.request;
  assert.ok(request, "expected the effect to carry an ApiRequest");
  // ApiRequest.method is a tagged enum in the generated bindings
  // (e.g. { kind: "get" }), but tolerate a plain string as well.
  const actualMethod =
    typeof request.method === "string"
      ? request.method
      : request.method && request.method.kind;
  assert.equal(
    String(actualMethod).toLowerCase(),
    String(method).toLowerCase(),
    `expected request method ${method}, got ${JSON.stringify(request.method)}`,
  );
  assert.equal(request.path, path);
}

function submitApiResponse(app, effectId, payload) {
  return app.submitApiResponse(effectId, {
    effect_id: effectId,
    status: 200,
    headers: [],
    body: Array.from(Buffer.from(JSON.stringify(payload))),
  });
}

function assertThrowsKind(fn, kind, check) {
  assert.throws(fn, (err) => {
    assert.equal(err.kind, kind, `expected error kind ${kind}, got ${JSON.stringify(err)}`);
    if (check) check(err);
    return true;
  });
}

function assertDocumentTabs(snapshot, expectedTabIds, expectedActiveTabId) {
  const tabs = snapshot.state.tabs;
  assert.ok(tabs, "expected snapshot state to include document tabs");
  assert.deepEqual(
    tabs.tabs.map((tab) => tab.id.value),
    expectedTabIds,
  );
  assert.equal(tabs.active_tab.value, expectedActiveTabId);
  assert.equal(tabs.tabs[0].pinned, true);
  assert.equal(tabs.tabs[0].id.value, "home");
}

test("creates an app with a valid config and reports initial state", () => {
  const config = validConfig();
  const app = new ItemsApp(config);
  assert.deepEqual(app.config(), config);
  const snapshot = app.snapshot();
  assert.equal(snapshot.closed, false);
  assert.equal(snapshot.state.list.kind, "idle");
  assert.equal(snapshot.state.detail.kind, "idle");
  assert.equal(snapshot.state.navigation.current_route.kind, "list");
  assertDocumentTabs(snapshot, ["home"], "home");
});

test("rejects an invalid config with an invalid_config error", () => {
  assertThrowsKind(() => new ItemsApp(invalidConfig()), "invalid_config", (err) => {
    assert.equal(typeof err.message, "string");
    assert.ok(err.message.length > 0);
  });
});

test("loads list and detail through API responses", () => {
  const app = new ItemsApp(validConfig());

  const loading = app.dispatch({ kind: "load_list" });
  assert.equal(loading.snapshot.state.list.kind, "loading");
  const listEffect = findEffect(loading, "fetch_list");
  assertRequest(listEffect, "GET", "/items?limit=10");
  const listEffectId = listEffect.effect_id;
  assert.ok(app.activeEffectIds().some((id) => id.value === listEffectId.value));

  const empty = submitApiResponse(app, listEffectId, []);
  assert.equal(empty.snapshot.state.list.kind, "empty");
  assert.deepEqual(app.activeEffectIds(), []);

  const reloading = app.dispatch({ kind: "load_list" });
  assert.equal(reloading.snapshot.state.list.kind, "loading");
  const reloadEffectId = fetchListEffectId(reloading);
  const items = [itemSummary("item-1", "One"), itemSummary("item-2", "Two")];
  const loaded = submitApiResponse(app, reloadEffectId, items);
  assert.equal(loaded.snapshot.state.list.kind, "loaded");
  assert.equal(loaded.snapshot.state.list.items.length, items.length);
  assert.deepEqual(
    loaded.snapshot.state.list.items.map((item) => item.id),
    items.map((item) => item.id),
  );
  assert.deepEqual(
    loaded.snapshot.state.list.items.map((item) => item.title),
    items.map((item) => item.title),
  );

  const opening = app.dispatch({ kind: "open_item", item_id: "item-1" });
  assert.equal(opening.snapshot.state.navigation.current_route.kind, "detail");
  assert.equal(opening.snapshot.state.navigation.current_route.item_id, "item-1");
  assert.equal(opening.snapshot.state.detail.kind, "loading");
  assert.equal(opening.snapshot.state.detail.item_id, "item-1");
  assertDocumentTabs(opening.snapshot, ["home", "item:item-1"], "item:item-1");
  const detailEffect = findEffect(opening, "fetch_detail");
  assertRequest(detailEffect, "GET", "/items/item-1");
  const detailEffectId = detailEffect.effect_id;
  assert.ok(app.activeEffectIds().some((id) => id.value === detailEffectId.value));

  const detail = itemDetail("item-1", "One");
  const detailLoaded = submitApiResponse(app, detailEffectId, detail);
  assert.equal(detailLoaded.snapshot.state.detail.kind, "loaded");
  assert.equal(detailLoaded.snapshot.state.detail.item.id, detail.id);
  assert.equal(detailLoaded.snapshot.state.detail.item.title, detail.title);
  assert.equal(detailLoaded.snapshot.state.detail.item.body, detail.body);
  assertDocumentTabs(detailLoaded.snapshot, ["home", "item:item-1"], "item:item-1");

  // Back acts only on the active detail tab, whose root is the detail
  // route, so it is rejected instead of returning to the list.
  assert.throws(() => app.dispatch({ kind: "back" }));
  assert.equal(app.snapshot().state.navigation.current_route.kind, "detail");
  assert.equal(app.snapshot().state.navigation.current_route.item_id, "item-1");
  assert.equal(app.navigationState().current_route.kind, "detail");
});

test("reports list and detail error states from effect results", () => {
  const app = new ItemsApp(validConfig());

  const loading = app.dispatch({ kind: "load_list" });
  const listResult = app.submitEffectResult(fetchListEffectId(loading), {
    kind: "list_load_failed",
    message: "offline",
  });
  assert.equal(listResult.snapshot.state.list.kind, "error");
  assert.equal(listResult.snapshot.state.list.message, "offline");

  const opening = app.dispatch({ kind: "open_item", item_id: "item-1" });
  const detailResult = app.submitEffectResult(fetchDetailEffectId(opening), {
    kind: "detail_load_failed",
    item_id: "item-1",
    message: "not found",
  });
  assert.equal(detailResult.snapshot.state.detail.kind, "error");
  assert.equal(detailResult.snapshot.state.detail.item_id, "item-1");
  assert.equal(detailResult.snapshot.state.detail.message, "not found");
});

test("rejects an empty item id with an empty_item_id error", () => {
  const app = new ItemsApp(validConfig());
  assertThrowsKind(
    () => app.dispatch({ kind: "open_item", item_id: "  " }),
    "empty_item_id",
  );
});

test("opens a deep link to a detail route and focuses the item tab", () => {
  const app = new ItemsApp(validConfig());
  const outcome = app.dispatch({
    kind: "open_deep_link",
    url: "https://example.com/items/detail?id=item-2",
  });
  assert.equal(outcome.snapshot.state.navigation.current_route.kind, "detail");
  assert.equal(outcome.snapshot.state.navigation.current_route.item_id, "item-2");
  assert.equal(outcome.snapshot.state.detail.kind, "loading");
  assertDocumentTabs(outcome.snapshot, ["home", "item:item-2"], "item:item-2");
  const detailEffect = findEffect(outcome, "fetch_detail");
  assertRequest(detailEffect, "GET", "/items/item-2");

  // Opening the same deep link again focuses the existing tab.
  const again = app.dispatch({
    kind: "open_deep_link",
    url: "https://example.com/items/detail?id=item-2",
  });
  assertDocumentTabs(again.snapshot, ["home", "item:item-2"], "item:item-2");

  // Back on the detail tab is rejected instead of returning to the list.
  assert.throws(() => app.dispatch({ kind: "back" }));
  assert.equal(app.snapshot().state.navigation.current_route.kind, "detail");
  assert.equal(app.navigationState().current_route.kind, "detail");
});

test("ignores stale effect results and close cancels active effects", () => {
  const app = new ItemsApp(validConfig());
  const before = app.snapshot();

  const stale = app.submitEffectResult({ value: "unknown" }, {
    kind: "list_loaded",
    items: [itemSummary("item-1", "One")],
  });
  assert.equal(stale.ignored, true);
  assert.deepEqual(stale.snapshot.state, before.state);

  const loading = app.dispatch({ kind: "load_list" });
  const effectId = fetchListEffectId(loading);
  assert.ok(app.activeEffectIds().some((id) => id.value === effectId.value));

  const cancelled = app.close();
  assert.ok(Array.isArray(cancelled) && cancelled.length > 0);
  assert.ok(
    cancelled.some((effect) => effect.effect_id && effect.effect_id.value === effectId.value),
    "expected close to cancel the active loading effect",
  );
  assert.deepEqual(app.activeEffectIds(), []);
  assert.equal(app.snapshot().closed, true);

  const afterClose = app.submitEffectResult(effectId, {
    kind: "list_loaded",
    items: [itemSummary("item-1", "One")],
  });
  assert.equal(afterClose.ignored, true);
  assert.equal(afterClose.snapshot.closed, true);
});

test("exposes last_transition on navigation and tabs and load_list does not advance it", () => {
  const app = new ItemsApp(validConfig());
  const before = app.snapshot();
  const loading = app.dispatch({ kind: "load_list" });
  assert.deepEqual(
    loading.snapshot.state.navigation.last_transition,
    before.state.navigation.last_transition,
  );
  assert.deepEqual(
    loading.snapshot.state.tabs.last_transition,
    before.state.tabs.last_transition,
  );
  const opening = app.dispatch({ kind: "open_item", item_id: "item-1" });
  const navigationLast = opening.snapshot.state.navigation.last_transition;
  assert.ok(navigationLast, "expected last_transition after open_item");
  assert.equal(navigationLast.kind.kind, "document_tab_open");
  assert.equal(opening.snapshot.state.tabs.last_transition.sequence_id, navigationLast.sequence_id);
  const deepLink = app.dispatch({ kind: "open_deep_link", url: "https://example.com/items/detail?id=item-2" });
  assert.equal(deepLink.snapshot.state.navigation.last_transition.kind.kind, "deep_link");
  assert.deepEqual(deepLink.snapshot.state.navigation.last_transition.transition, { kind: "none" });
  assert.ok(deepLink.snapshot.state.navigation.last_transition.sequence_id > navigationLast.sequence_id);
});

test("observer receives snapshots and stops after removal", () => {
  const app = new ItemsApp(validConfig());
  const snapshots = [];
  const id = app.addObserver((snapshot) => snapshots.push(snapshot));
  app.dispatch({ kind: "load_list" });
  assert.equal(snapshots.length, 1);
  assert.equal(snapshots[0].state.list.kind, "loading");
  assert.equal(app.removeObserver(id), true);
  assert.equal(app.removeObserver(id), false);
  // Use a distinct, state-changing dispatch after removal so the
  // assertion proves removal rather than a no-op dispatch.
  app.dispatch({ kind: "open_item", item_id: "item-1" });
  assert.equal(snapshots.length, 1);
});
