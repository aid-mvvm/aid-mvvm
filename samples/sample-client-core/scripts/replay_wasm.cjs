#!/usr/bin/env node
"use strict";

const fs = require("fs");
const path = require("path");

function normalize(value) {
  if (value === undefined) {
    return null;
  }
  if (value instanceof Uint8Array) {
    return Array.from(value);
  }
  if (Array.isArray(value)) {
    return value.map((item) => normalize(item));
  }
  if (value !== null && typeof value === "object") {
    const result = {};
    for (const key of Object.keys(value)) {
      result[key] = normalize(value[key]);
    }
    return result;
  }
  return value;
}

function deepEqual(a, b) {
  const left = normalize(a);
  const right = normalize(b);
  if (left === right) {
    return true;
  }
  if (left === null || right === null || typeof left !== "object" || typeof right !== "object") {
    return false;
  }
  if (Array.isArray(left) || Array.isArray(right)) {
    if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) {
      return false;
    }
    return left.every((item, index) => deepEqual(item, right[index]));
  }
  const leftKeys = Object.keys(left);
  const rightKeys = Object.keys(right);
  if (leftKeys.length !== rightKeys.length) {
    return false;
  }
  return leftKeys.every(
    (key) => Object.prototype.hasOwnProperty.call(right, key) && deepEqual(left[key], right[key])
  );
}

function getCancelledEffects(outcome) {
  if (outcome.cancelled_effects !== undefined) {
    return outcome.cancelled_effects;
  }
  if (outcome.cancelledEffects !== undefined) {
    return outcome.cancelledEffects;
  }
  return [];
}

function outcomeToJson(outcome) {
  const snapshot = outcome.snapshot;
  const cancelledEffects = getCancelledEffects(outcome);
  const result = {
    state: snapshot.state,
    effects: outcome.effects,
  };
  if (cancelledEffects && cancelledEffects.length > 0) {
    result.cancelled_effects = cancelledEffects;
  }
  result.navigation = snapshot.state.navigation;
  result.ignored = outcome.ignored;
  result.queued = outcome.queued;
  return normalize(result);
}

function errorToJson(app, error) {
  const snapshot = app.snapshot();
  return normalize({
    state: snapshot.state,
    effects: [],
    navigation: snapshot.state.navigation,
    ignored: false,
    queued: false,
    error: { kind: "reducer", error },
  });
}

function executeStep(app, inputData) {
  const kind = inputData && typeof inputData === "object" ? inputData.kind : undefined;
  try {
    if (kind === "event") {
      return outcomeToJson(app.dispatch(inputData.event));
    }
    if (kind === "effect_result") {
      return outcomeToJson(app.submitEffectResult(inputData.effect_id, inputData.event));
    }
    if (kind === "api_response") {
      return outcomeToJson(app.submitApiResponse(inputData.effect_id, inputData.response));
    }
    if (kind === "close_screen") {
      const cancelled = app.close();
      const snapshot = app.snapshot();
      const result = {
        state: snapshot.state,
        effects: [],
      };
      if (cancelled && cancelled.length > 0) {
        result.cancelled_effects = cancelled;
      }
      result.navigation = snapshot.state.navigation;
      result.ignored = false;
      result.queued = false;
      return normalize(result);
    }
    throw new Error(`unknown conformance input kind: ${JSON.stringify(kind)}`);
  } catch (error) {
    return errorToJson(app, error);
  }
}

function parseArgs(argv) {
  let bindingsDir = null;
  let sequencePath = null;
  let outPath = null;
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--bindings-dir") {
      bindingsDir = argv[index + 1];
      index += 1;
    } else if (arg.startsWith("--bindings-dir=")) {
      bindingsDir = arg.slice("--bindings-dir=".length);
    } else if (arg === "--out") {
      outPath = argv[index + 1];
      index += 1;
    } else if (arg.startsWith("--out=")) {
      outPath = arg.slice("--out=".length);
    } else if (arg.startsWith("-")) {
      throw new Error(`unknown argument: ${arg}`);
    } else if (sequencePath === null) {
      sequencePath = arg;
    } else {
      throw new Error(`unexpected argument: ${arg}`);
    }
  }
  if (!bindingsDir) {
    throw new Error("--bindings-dir is required");
  }
  if (!sequencePath) {
    throw new Error("sequence path is required");
  }
  return { bindingsDir, sequencePath, outPath };
}

function main() {
  const { bindingsDir, sequencePath, outPath } = parseArgs(process.argv.slice(2));

  const bindings = require(path.join(bindingsDir, "sample_client_core.js"));
  const SampleApp =
    bindings.SampleApp || (bindings.default && bindings.default.SampleApp) || bindings.default;
  if (typeof SampleApp !== "function") {
    throw new Error("SampleApp not found in generated bindings");
  }

  const sequence = JSON.parse(fs.readFileSync(sequencePath, "utf-8"));

  if (sequence.schema_version !== 1) {
    throw new Error(
      `unsupported schema_version: ${JSON.stringify(sequence.schema_version)} (expected 1)`
    );
  }

  const app = new SampleApp(sequence.config);

  const snapshot = app.snapshot();
  if (!deepEqual(snapshot.state, sequence.initial_state)) {
    throw new Error(
      `initial state mismatch: constructed state differs from initial_state in sequence '${sequence.name}'`
    );
  }
  if (!deepEqual(app.navigationState(), sequence.initial_navigation)) {
    throw new Error(
      `initial navigation mismatch: constructed navigation differs from initial_navigation in sequence '${sequence.name}'`
    );
  }

  const recordedSteps = [];
  for (const step of sequence.steps) {
    const stepObject = {};
    if (step.label !== undefined && step.label !== null) {
      stepObject.label = step.label;
    }
    stepObject.input = step.input;
    stepObject.expected = executeStep(app, step.input);
    recordedSteps.push(stepObject);
  }

  const output = {
    schema_version: sequence.schema_version,
    name: sequence.name,
  };
  if (sequence.description !== undefined && sequence.description !== null) {
    output.description = sequence.description;
  }
  output.config = sequence.config;
  output.initial_state = sequence.initial_state;
  output.initial_navigation = sequence.initial_navigation;
  output.steps = recordedSteps;

  const rendered = JSON.stringify(output, null, 2) + "\n";
  if (outPath) {
    fs.writeFileSync(outPath, rendered, "utf-8");
  } else {
    process.stdout.write(rendered);
  }
}

try {
  main();
} catch (error) {
  console.error(`error: ${error && error.message ? error.message : error}`);
  process.exit(1);
}
