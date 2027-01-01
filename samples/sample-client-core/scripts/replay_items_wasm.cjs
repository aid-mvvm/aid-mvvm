#!/usr/bin/env node
"use strict";
const fs = require("fs");
const path = require("path");

function normalize(value) {
  if (value === undefined) return null;
  if (value instanceof Uint8Array) return Array.from(value);
  if (Array.isArray(value)) return value.map(normalize);
  if (value !== null && typeof value === "object") {
    const result = {};
    for (const key of Object.keys(value)) result[key] = normalize(value[key]);
    return result;
  }
  return value;
}
function deepEqual(a, b) {
  const left = normalize(a); const right = normalize(b);
  if (left === right) return true;
  if (left === null || right === null || typeof left !== "object" || typeof right !== "object") return false;
  if (Array.isArray(left) || Array.isArray(right)) {
    if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) return false;
    return left.every((item, index) => deepEqual(item, right[index]));
  }
  const leftKeys = Object.keys(left); const rightKeys = Object.keys(right);
  if (leftKeys.length !== rightKeys.length) return false;
  return leftKeys.every((key) => Object.prototype.hasOwnProperty.call(right, key) && deepEqual(left[key], right[key]));
}
function getCancelledEffects(outcome) {
  if (outcome.cancelled_effects !== undefined) return outcome.cancelled_effects;
  if (outcome.cancelledEffects !== undefined) return outcome.cancelledEffects;
  return [];
}
function getEffectSchedules(outcome) {
  if (outcome.effect_schedules !== undefined) return outcome.effect_schedules;
  if (outcome.effectSchedules !== undefined) return outcome.effectSchedules;
  return [];
}
function getPriorityChanges(outcome) {
  if (outcome.priority_changes !== undefined) return outcome.priority_changes;
  if (outcome.priorityChanges !== undefined) return outcome.priorityChanges;
  return [];
}
function isNonDefaultSchedule(schedule) {
  if (!schedule || typeof schedule !== "object") return false;
  if (schedule.screen_id !== undefined && schedule.screen_id !== null) return true;
  if (schedule.screenId !== undefined && schedule.screenId !== null) return true;
  if (Array.isArray(schedule.prerequisite_effect_ids) && schedule.prerequisite_effect_ids.length > 0) return true;
  if (Array.isArray(schedule.prerequisiteEffectIds) && schedule.prerequisiteEffectIds.length > 0) return true;
  const priority = schedule.priority;
  if (priority !== undefined && priority !== null) {
    const kind = typeof priority === "string" ? priority : priority.kind;
    if (kind !== undefined && kind !== "normal") return true;
  }
  return false;
}
function hasNonDefaultSchedule(schedules) {
  return Array.isArray(schedules) && schedules.some(isNonDefaultSchedule);
}
function outcomeToJson(outcome) {
  const snapshot = outcome.snapshot;
  const cancelledEffects = getCancelledEffects(outcome);
  const result = { state: snapshot.state, effects: outcome.effects };
  if (cancelledEffects && cancelledEffects.length > 0) result.cancelled_effects = cancelledEffects;
  result.navigation = snapshot.state.navigation;
  result.ignored = outcome.ignored;
  result.queued = outcome.queued;
  result.saved_tabs = null;
  if (outcome.effect_schedules !== undefined || outcome.effectSchedules !== undefined) result.effect_schedules = getEffectSchedules(outcome);
  if (outcome.priority_changes !== undefined || outcome.priorityChanges !== undefined) result.priority_changes = getPriorityChanges(outcome);
  return normalize(result);
}
function errorToJson(app, error) {
  const snapshot = app.snapshot();
  return normalize({ state: snapshot.state, effects: [], navigation: snapshot.state.navigation, ignored: false, queued: false, saved_tabs: null, error: { kind: "reducer", error } });
}
function executeStep(app, inputData, savedState) {
  const kind = inputData && typeof inputData === "object" ? inputData.kind : undefined;
  if (kind === "restore_saved_tabs" && !savedState.saved) {
    throw new Error("restore_saved_tabs requires a previous save_tabs");
  }
  try {
    if (kind === "dispatch_with_observer") {
      const result = app.dispatchWithObserver(inputData.event, inputData.queued_event);
      const converted = outcomeToJson(result.outcome);
      converted.observer_queued = result.observer_queued;
      return normalize(converted);
    }
    if (kind === "event") return outcomeToJson(app.dispatch(inputData.event));
    if (kind === "effect_result") return outcomeToJson(app.submitEffectResult(inputData.effect_id, inputData.event));
    if (kind === "api_response") return outcomeToJson(app.submitApiResponse(inputData.effect_id, inputData.response));
    if (kind === "save_tabs") {
      const json = app.saveTabs();
      savedState.saved = json;
      const snapshot = app.snapshot();
      return normalize({ state: snapshot.state, effects: [], navigation: snapshot.state.navigation, ignored: false, queued: false, saved_tabs: json });
    }
    if (kind === "restore_saved_tabs") return outcomeToJson(app.restoreTabs(savedState.saved));
    if (kind === "close_screen") {
      const cancelled = app.close();
      const snapshot = app.snapshot();
      const result = { state: snapshot.state, effects: [] };
      if (cancelled && cancelled.length > 0) result.cancelled_effects = cancelled;
      result.navigation = snapshot.state.navigation; result.ignored = false; result.queued = false; result.saved_tabs = null;
      return normalize(result);
    }
    throw new Error(`unknown conformance input kind: ${JSON.stringify(kind)}`);
  } catch (error) { return errorToJson(app, error); }
}
function parseArgs(argv) {
  let bindingsDir = null; let sequencePath = null;
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--bindings-dir") { bindingsDir = argv[index + 1]; index += 1; }
    else if (arg.startsWith("--bindings-dir=")) bindingsDir = arg.slice("--bindings-dir=".length);
    else if (arg.startsWith("-")) throw new Error(`unknown argument: ${arg}`);
    else if (sequencePath === null) sequencePath = arg;
    else throw new Error(`unexpected argument: ${arg}`);
  }
  if (!bindingsDir) throw new Error("--bindings-dir is required");
  if (!sequencePath) throw new Error("fixture file or directory path is required");
  return { bindingsDir, sequencePath };
}
function defaultConfig() {
  return { api_base_url: "https://example.test", environment: "test", max_items: 10 };
}
function compareExpected(source, index, label, expected, actual) {
  const fields = [];
  if (!deepEqual(expected.state, actual.state)) fields.push("state");
  if (!deepEqual(expected.effects, actual.effects)) fields.push("effects");
  if (!deepEqual(expected.cancelled_effects || [], actual.cancelled_effects || [])) fields.push("cancelled_effects");
  if (!deepEqual(expected.navigation, actual.navigation)) fields.push("navigation");
  if (!deepEqual(expected.ignored, actual.ignored)) fields.push("ignored");
  if (expected.queued !== undefined && !deepEqual(expected.queued, actual.queued)) fields.push("queued");
  if (!deepEqual(expected.error, actual.error)) fields.push("error");
  if (!deepEqual(expected.saved_tabs ?? null, actual.saved_tabs ?? null)) fields.push("saved_tabs");
  if (!deepEqual(expected.observer_queued ?? null, actual.observer_queued ?? null)) fields.push("observer_queued");
  const expectedSchedules = expected.effect_schedules || [];
  const actualSchedules = actual.effect_schedules || [];
  if ((expectedSchedules.length > 0 || hasNonDefaultSchedule(actualSchedules)) && !deepEqual(expectedSchedules, actualSchedules)) fields.push("effect_schedules");
  const expectedPriorityChanges = expected.priority_changes || [];
  const actualPriorityChanges = actual.priority_changes || [];
  if ((expectedPriorityChanges.length > 0 || actualPriorityChanges.length > 0) && !deepEqual(expectedPriorityChanges, actualPriorityChanges)) fields.push("priority_changes");
  if (fields.length > 0) throw new Error(`${source}: step ${index} (${JSON.stringify(label)}) differs in fields ${JSON.stringify(fields)}: expected ${JSON.stringify(expected)}, actual ${JSON.stringify(actual)}`);
}
function replayFixture(ItemsApp, source, sequence) {
  if (sequence.schema_version !== 1) throw new Error(`${source}: unsupported schema_version: ${JSON.stringify(sequence.schema_version)} (expected 1)`);
  const app = new ItemsApp(sequence.config || defaultConfig());
  const snapshot = app.snapshot();
  if (!deepEqual(snapshot.state, sequence.initial_state)) throw new Error(`${source}: initial state mismatch in sequence '${sequence.name}'`);
  if (!deepEqual(app.navigationState(), sequence.initial_navigation)) throw new Error(`${source}: initial navigation mismatch in sequence '${sequence.name}'`);
  const savedState = { saved: null };
  for (let index = 0; index < sequence.steps.length; index += 1) {
    const step = sequence.steps[index];
    compareExpected(source, index, step.label, step.expected, executeStep(app, step.input, savedState));
  }
}
function main() {
  const { bindingsDir, sequencePath } = parseArgs(process.argv.slice(2));
  const bindings = require(path.resolve(path.join(bindingsDir, "sample_client_core.js")));
  const ItemsApp = bindings.ItemsApp || (bindings.default && bindings.default.ItemsApp) || bindings.default;
  if (typeof ItemsApp !== "function") throw new Error("ItemsApp not found in generated bindings");
  const stat = fs.statSync(sequencePath);
  const files = stat.isDirectory()
    ? fs.readdirSync(sequencePath).filter((name) => name.endsWith(".json")).sort().map((name) => path.join(sequencePath, name))
    : [sequencePath];
  if (files.length === 0) throw new Error(`no fixture files found in ${sequencePath}`);
  for (const file of files) replayFixture(ItemsApp, file, JSON.parse(fs.readFileSync(file, "utf-8")));
  console.log(`ok: ${files.length} items fixture(s) match via WASM`);
}
try { main(); } catch (error) { console.error(`error: ${error && error.message ? error.message : error}`); process.exit(1); }
