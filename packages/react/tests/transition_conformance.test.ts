// Replays the shared navigation transition fixture through the web transition planner.
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  planNavigationTransition,
  type ResolvedNavigationTransition,
  type TransitionPlan,
} from "../src/transition.js";

const testDir = path.dirname(fileURLToPath(import.meta.url));
const fixturePath = path.join(testDir, "fixtures", "navigation_transitions.json");
const sourcePath = path.join(testDir, "fixtures", "navigation_transitions.source.json");
const canonicalPath = path.resolve(
  testDir,
  "../../../crates/aid-mvvm-router/fixtures/transitions/navigation_transitions.json",
);

const EXPECTED_SOURCE = {
  repository: "aid-mvvm/aid-mvvm",
  path: "crates/aid-mvvm-router/fixtures/transitions/navigation_transitions.json",
  commit: "c85e6b3b1ed52d8acf85ec5571c491f9d735e72d",
} as const;

interface FixtureInput {
  rtl?: boolean;
  reduced_motion?: boolean;
  zoom_source_present?: boolean;
  custom_registered?: boolean;
  command_transition?: { kind?: string; name?: string };
}

interface FixtureCase {
  id: string;
  input?: FixtureInput;
  expected: {
    transition: ResolvedNavigationTransition | null;
    error?: string;
  };
}

interface Fixture {
  schema_version: number;
  fixture_version: number;
  cases: FixtureCase[];
}

interface ExpectedPlan {
  animate: boolean;
  motion: TransitionPlan["motion"];
  slideDirection: TransitionPlan["slideDirection"];
  physicalSlide: TransitionPlan["physicalSlide"];
  modalPresentation: TransitionPlan["modalPresentation"];
  durationMs: number;
  customName: string | null;
  usedFallback: boolean;
  viewTransitionName: string | null;
}

function slidePlan(
  slideDirection: NonNullable<TransitionPlan["slideDirection"]>,
  physicalSlide: NonNullable<TransitionPlan["physicalSlide"]>,
): ExpectedPlan {
  return {
    animate: true,
    motion: "slide",
    slideDirection,
    physicalSlide,
    modalPresentation: null,
    durationMs: 300,
    customName: null,
    usedFallback: false,
    viewTransitionName: null,
  };
}

function fadePlan(durationMs = 300): ExpectedPlan {
  return {
    animate: true,
    motion: "fade",
    slideDirection: null,
    physicalSlide: null,
    modalPresentation: null,
    durationMs,
    customName: null,
    usedFallback: false,
    viewTransitionName: null,
  };
}

function nonePlan(): ExpectedPlan {
  return {
    animate: false,
    motion: "none",
    slideDirection: null,
    physicalSlide: null,
    modalPresentation: null,
    durationMs: 0,
    customName: null,
    usedFallback: false,
    viewTransitionName: null,
  };
}

const EXPECTED: Record<string, ExpectedPlan> = {
  push_slide_leading: slidePlan("leading", "left"),
  pop_reverses_entering: slidePlan("trailing", "right"),
  pop_to_root_multi_pop: slidePlan("trailing", "right"),
  push_slide_trailing: slidePlan("trailing", "right"),
  push_slide_up: slidePlan("up", "up"),
  push_slide_down: slidePlan("down", "down"),
  push_fade: fadePlan(),
  push_scale: {
    animate: true,
    motion: "scale",
    slideDirection: null,
    physicalSlide: null,
    modalPresentation: null,
    durationMs: 300,
    customName: null,
    usedFallback: false,
    viewTransitionName: null,
  },
  present_sheet: slidePlan("trailing", "right"),
  configured_sheet_medium: slidePlan("trailing", "right"),
  configured_sheet_large: slidePlan("trailing", "right"),
  configured_sheet_fraction: slidePlan("trailing", "right"),
  configured_sheet_fixed_height: slidePlan("trailing", "right"),
  present_full_screen: slidePlan("trailing", "right"),
  present_popover: slidePlan("trailing", "right"),
  present_alert: slidePlan("trailing", "right"),
  fixed_tab_switch_none: nonePlan(),
  document_tab_open: slidePlan("trailing", "right"),
  document_tab_close: slidePlan("leading", "left"),
  document_tab_select: nonePlan(),
  document_tab_reorder: fadePlan(),
  replace_fade: fadePlan(),
  reset_fade: fadePlan(),
  zoom_present_source: {
    animate: true,
    motion: "zoom",
    slideDirection: null,
    physicalSlide: null,
    modalPresentation: null,
    durationMs: 300,
    customName: null,
    usedFallback: false,
    viewTransitionName: "aid-vt-hero",
  },
  zoom_missing_source: slidePlan("trailing", "right"),
  deep_link_reducer_none: nonePlan(),
  restore_none: nonePlan(),
  custom_registered: {
    animate: true,
    motion: "custom",
    slideDirection: null,
    physicalSlide: null,
    modalPresentation: null,
    durationMs: 300,
    customName: "hero_zoom",
    usedFallback: false,
    viewTransitionName: null,
  },
  custom_unregistered: {
    animate: true,
    motion: "fade",
    slideDirection: null,
    physicalSlide: null,
    modalPresentation: null,
    durationMs: 300,
    customName: null,
    usedFallback: true,
    viewTransitionName: null,
  },
  command_override_beats_route: slidePlan("leading", "left"),
  interrupted_sequence_latest_wins: fadePlan(),
  pop_on_empty_no_op_or_rejected: nonePlan(),
  reduced_motion_fade: fadePlan(150),
  android_animations_disabled_none: nonePlan(),
  rtl_slide_leading_mirrored_platform_only: slidePlan("leading", "right"),
  invalid_duration_rejected: nonePlan(),
  reducer_push_platform_default: slidePlan("trailing", "right"),
};

function loadFixture(): Fixture {
  return JSON.parse(fs.readFileSync(fixturePath, "utf8")) as Fixture;
}

function loadSourceMetadata(): unknown {
  return JSON.parse(fs.readFileSync(sourcePath, "utf8")) as unknown;
}

function optionsFor(input: FixtureInput | undefined) {
  const registeredCustomTransitions: string[] = [];
  if (
    input?.custom_registered === true &&
    input.command_transition?.kind === "custom" &&
    typeof input.command_transition.name === "string"
  ) {
    registeredCustomTransitions.push(input.command_transition.name);
  }
  return {
    rtl: input?.rtl ?? false,
    reducedMotion: input?.reduced_motion ?? false,
    sourceElementPresent: input?.zoom_source_present ?? false,
    registeredCustomTransitions,
  };
}

function assertPlanMatches(actual: TransitionPlan, expected: ExpectedPlan, caseId: string): void {
  assert.equal(actual.animate, expected.animate, `${caseId}: animate`);
  assert.equal(actual.motion, expected.motion, `${caseId}: motion`);
  assert.equal(actual.slideDirection, expected.slideDirection, `${caseId}: slideDirection`);
  assert.equal(actual.physicalSlide, expected.physicalSlide, `${caseId}: physicalSlide`);
  assert.deepEqual(
    actual.modalPresentation,
    expected.modalPresentation,
    `${caseId}: modalPresentation`,
  );
  assert.equal(actual.durationMs, expected.durationMs, `${caseId}: durationMs`);
  assert.equal(actual.customName, expected.customName, `${caseId}: customName`);
  assert.equal(actual.usedFallback, expected.usedFallback, `${caseId}: usedFallback`);
  assert.equal(
    actual.viewTransitionName,
    expected.viewTransitionName,
    `${caseId}: viewTransitionName`,
  );
}

function replayCases(
  cases: readonly FixtureCase[],
  mapping: Readonly<Record<string, ExpectedPlan>>,
): void {
  if (cases.length === 0) {
    throw new Error("fixture is empty");
  }
  const seen = new Set<string>();
  for (const fixtureCase of cases) {
    if (seen.has(fixtureCase.id)) {
      throw new Error(`duplicate fixture case id: ${fixtureCase.id}`);
    }
    seen.add(fixtureCase.id);
  }
  for (const mappingId of Object.keys(mapping)) {
    if (!seen.has(mappingId)) {
      throw new Error(`mapping contains unknown case id: ${mappingId}`);
    }
  }
  for (const fixtureCase of cases) {
    if (!(fixtureCase.id in mapping)) {
      throw new Error(`missing mapping for fixture case: ${fixtureCase.id}`);
    }
    const expected = mapping[fixtureCase.id];
    const options = optionsFor(fixtureCase.input);
    if (fixtureCase.expected.transition === null) {
      assert.equal(typeof fixtureCase.expected.error, "string", `${fixtureCase.id}: error`);
      assert.notEqual(fixtureCase.expected.error, "", `${fixtureCase.id}: error`);
      assertPlanMatches(planNavigationTransition(null, options), expected, fixtureCase.id);
    } else {
      assertPlanMatches(
        planNavigationTransition(fixtureCase.expected.transition, options),
        expected,
        fixtureCase.id,
      );
    }
  }
}

describe("navigation transition conformance", () => {
  it("records the canonical source metadata for the copied fixture", () => {
    assert.deepEqual(loadSourceMetadata(), EXPECTED_SOURCE);
  });

  it("matches the fixture schema versions and is byte-identical to the canonical fixture", () => {
    const fixture = loadFixture();
    assert.equal(fixture.schema_version, 1);
    assert.equal(fixture.fixture_version, 1);
    assert.deepEqual(fs.readFileSync(fixturePath), fs.readFileSync(canonicalPath));
  });

  it("replays every fixture case through planNavigationTransition with the mapped web result", () => {
    replayCases(loadFixture().cases, EXPECTED);
  });

  it("fails when a fixture case has no mapping", () => {
    const { push_fade: _removed, ...rest } = EXPECTED;
    void _removed;
    assert.throws(() => replayCases(loadFixture().cases, rest), /push_fade/);
  });

  it("fails when an extra unknown case is added without a mapping", () => {
    const extraCase: FixtureCase = {
      id: "unknown_extra_case",
      input: {},
      expected: { transition: null, error: "unknown" },
    };
    assert.throws(
      () => replayCases([...loadFixture().cases, extraCase], EXPECTED),
      /unknown_extra_case/,
    );
  });

  it("fails when the mapping contains an id that is not in the fixture", () => {
    assert.throws(
      () => replayCases(loadFixture().cases, { ...EXPECTED, unknown_mapping_id: nonePlan() }),
      /unknown_mapping_id/,
    );
  });

  it("fails when fixture case ids are duplicated or the fixture is empty", () => {
    const cases = loadFixture().cases;
    assert.throws(() => replayCases([cases[0], cases[0]], EXPECTED), /duplicate/);
    assert.throws(() => replayCases([], EXPECTED), /empty/);
  });
});
