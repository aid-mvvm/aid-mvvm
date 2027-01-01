import "./setup-dom.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  planTransitionForBoundary,
  startTransitionDiagnostics,
  keyframesForPlan,
} from "../src/transition_runner.js";
import type { ResolvedNavigationTransition } from "../src/transition.js";

function resolved(overrides: Partial<ResolvedNavigationTransition> = {}): ResolvedNavigationTransition {
  return {
    sequence_id: 1,
    kind: { kind: "push" },
    transition: { kind: "slide", direction: { kind: "trailing" }, timing: { kind: "duration", duration_ms: 200, easing: { kind: "ease_out" } } },
    direction: { kind: "forward" },
    ...overrides,
  };
}

test("planTransitionForBoundary plans slide and respects reduced motion fade", () => {
  const plan = planTransitionForBoundary(resolved());
  assert.equal(plan.motion, "slide");
  // "trailing" in LTR: incoming enters from the right (translateX(100%) -> 0).
  assert.equal(plan.physicalSlide, "right");
  const reduced = planTransitionForBoundary(resolved(), { reducedMotion: true });
  assert.equal(reduced.motion, "fade");
  assert.equal(reduced.durationMs <= 150, true);
});

test("keyframesForPlan only uses transform and opacity", () => {
  const plan = planTransitionForBoundary(resolved());
  const frames = keyframesForPlan(plan)!;
  for (const frame of frames) {
    assert.deepEqual(Object.keys(frame).sort(), ["opacity", "transform"]);
  }
});

test("diagnostics helper reports counts without throwing", async () => {
  const handle = startTransitionDiagnostics(7);
  await new Promise((r) => setTimeout(r, 30));
  const report = handle.stop();
  assert.equal(report.sequenceId, 7);
  assert.equal(typeof report.frameCount, "number");
  assert.equal(typeof report.missedFrames, "number");
  assert.equal(typeof report.longTasks, "number");
  assert.equal(typeof report.budgetMisses, "number");
  assert.match(report.refreshAssumption, /60 Hz/);
});
