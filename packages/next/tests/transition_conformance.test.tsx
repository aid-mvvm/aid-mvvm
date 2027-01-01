// Replays the shared navigation transition fixture through the Next.js App Router transition boundary.
import "./setup-dom.js";
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { AppRouterTransitionBoundary } from "../src/transition_boundary.js";

const testDir = path.dirname(fileURLToPath(import.meta.url));
const fixturePath = path.join(
  testDir,
  "..",
  "..",
  "react",
  "tests",
  "fixtures",
  "navigation_transitions.json",
);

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
    transition: any | null;
    error?: string;
  };
}

interface Fixture {
  schema_version: number;
  fixture_version: number;
  cases: FixtureCase[];
}

type ExpectedObservable =
  | { kind: "slide"; transform: string; durationMs: number }
  | { kind: "fade"; durationMs: number }
  | { kind: "scale"; durationMs: number }
  | { kind: "viewTransition"; viewTransitionName: string }
  | { kind: "custom"; name: string }
  | { kind: "none" };

const slide = (transform: string, durationMs = 300): ExpectedObservable => ({
  kind: "slide",
  transform,
  durationMs,
});
const fade = (durationMs = 300): ExpectedObservable => ({ kind: "fade", durationMs });
const none = (): ExpectedObservable => ({ kind: "none" });

const EXPECTED: Record<string, ExpectedObservable> = {
  push_slide_leading: slide("translateX(-100%)"),
  pop_reverses_entering: slide("translateX(100%)"),
  pop_to_root_multi_pop: slide("translateX(100%)"),
  push_slide_trailing: slide("translateX(100%)"),
  push_slide_up: slide("translateY(-100%)"),
  push_slide_down: slide("translateY(100%)"),
  push_fade: fade(),
  push_scale: { kind: "scale", durationMs: 300 },
  present_sheet: slide("translateX(100%)"),
  configured_sheet_medium: slide("translateX(100%)"),
  configured_sheet_large: slide("translateX(100%)"),
  configured_sheet_fraction: slide("translateX(100%)"),
  configured_sheet_fixed_height: slide("translateX(100%)"),
  present_full_screen: slide("translateX(100%)"),
  present_popover: slide("translateX(100%)"),
  present_alert: slide("translateX(100%)"),
  fixed_tab_switch_none: none(),
  document_tab_open: slide("translateX(100%)"),
  document_tab_close: slide("translateX(-100%)"),
  document_tab_select: none(),
  document_tab_reorder: fade(),
  replace_fade: fade(),
  reset_fade: fade(),
  zoom_present_source: { kind: "viewTransition", viewTransitionName: "aid-vt-hero--1" },
  zoom_missing_source: slide("translateX(100%)"),
  deep_link_reducer_none: none(),
  restore_none: none(),
  custom_registered: { kind: "custom", name: "hero_zoom" },
  custom_unregistered: fade(),
  command_override_beats_route: slide("translateX(-100%)"),
  interrupted_sequence_latest_wins: fade(),
  pop_on_empty_no_op_or_rejected: none(),
  reduced_motion_fade: fade(150),
  android_animations_disabled_none: none(),
  rtl_slide_leading_mirrored_platform_only: slide("translateX(100%)"),
  invalid_duration_rejected: none(),
  reducer_push_platform_default: slide("translateX(100%)"),
};

function loadFixture(): Fixture {
  return JSON.parse(fs.readFileSync(fixturePath, "utf8")) as Fixture;
}

function makeProps(overrides: any = {}) {
  return {
    store: null,
    initialSnapshot: {
      revision: 0,
      closed: false,
      state: { navigation: { path: "/home", params: [] } },
    },
    adapter: {
      href: "/home",
      push: () => {},
      replace: () => {},
      back: () => {},
    },
    getNavigation: (snapshot: any) => snapshot.state.navigation,
    ...overrides,
  };
}

const tick = () => new Promise((r) => setTimeout(r, 0));

async function mount(element: any) {
  const container = document.createElement("div");
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () => {
    root.render(element);
  });
  return { container, root };
}

async function replayCase(fixtureCase: FixtureCase, expected: ExpectedObservable): Promise<void> {
  const input = fixtureCase.input ?? {};
  const animateCalls: Array<{ keyframes: any; options: any }> = [];
  const viewTransitionCalls: Array<{ name: string | null }> = [];
  const customCalls: string[] = [];
  let current: any = null;
  const originalAnimate = (HTMLElement.prototype as any).animate;
  const hadViewTransition = "startViewTransition" in document;
  const originalViewTransition = (document as any).startViewTransition;
  let root: any = null;
  let unmounted = false;
  try {
    (HTMLElement.prototype as any).animate = (keyframes: any, options: any) => {
      animateCalls.push({ keyframes, options });
      return { finished: Promise.resolve(), cancel() {} };
    };
    if (expected.kind === "viewTransition") {
      (document as any).startViewTransition = (cb: () => void) => {
        cb();
        const el = document.querySelector(".aid-navigation-transition-boundary");
        viewTransitionCalls.push({
          name: el
            ? (el as HTMLElement).style.getPropertyValue("view-transition-name") || null
            : null,
        });
        return {
          finished: Promise.resolve(),
          ready: Promise.resolve(),
          updateCallbackDone: Promise.resolve(),
        };
      };
    } else {
      delete (document as any).startViewTransition;
    }
    const customTransitions =
      input.custom_registered === true &&
      input.command_transition?.kind === "custom" &&
      typeof input.command_transition.name === "string"
        ? {
            [input.command_transition.name]: () => {
              customCalls.push(input.command_transition!.name!);
            },
          }
        : undefined;
    const makeElement = () =>
      createElement(
        AppRouterTransitionBoundary as any,
        makeProps({
          transitions: true,
          getLastTransition: () => current,
          rtl: input.rtl ?? false,
          reducedMotion: input.reduced_motion ?? false,
          sourceElementPresent: input.zoom_source_present,
          customTransitions,
        }),
        createElement("span", null, "child"),
      );
    const mounted = await mount(makeElement());
    root = mounted.root;
    await tick();
    await tick();
    assert.equal(animateCalls.length, 0, `${fixtureCase.id}: initial render must not animate`);
    assert.equal(
      viewTransitionCalls.length,
      0,
      `${fixtureCase.id}: initial render must not use view transitions`,
    );
    assert.equal(
      customCalls.length,
      0,
      `${fixtureCase.id}: initial render must not call custom handlers`,
    );
    current = fixtureCase.expected.transition;
    await act(async () => {
      root.render(makeElement());
    });
    await tick();
    await tick();
    switch (expected.kind) {
      case "none":
        assert.equal(animateCalls.length, 0, `${fixtureCase.id}: expected no animation`);
        assert.equal(
          viewTransitionCalls.length,
          0,
          `${fixtureCase.id}: expected no view transition`,
        );
        assert.equal(customCalls.length, 0, `${fixtureCase.id}: expected no custom handler`);
        break;
      case "slide":
        assert.equal(animateCalls.length, 1, `${fixtureCase.id}: expected one animation`);
        assert.equal(
          animateCalls[0].keyframes[0].transform,
          expected.transform,
          `${fixtureCase.id}: slide transform`,
        );
        assert.equal(
          animateCalls[0].options.duration,
          expected.durationMs,
          `${fixtureCase.id}: duration`,
        );
        break;
      case "fade":
        assert.equal(animateCalls.length, 1, `${fixtureCase.id}: expected one animation`);
        assert.equal(
          animateCalls[0].keyframes[0].opacity,
          "0",
          `${fixtureCase.id}: fade from opacity`,
        );
        assert.equal(
          animateCalls[0].keyframes[1].opacity,
          "1",
          `${fixtureCase.id}: fade to opacity`,
        );
        assert.equal(
          animateCalls[0].options.duration,
          expected.durationMs,
          `${fixtureCase.id}: duration`,
        );
        break;
      case "scale":
        assert.equal(animateCalls.length, 1, `${fixtureCase.id}: expected one animation`);
        assert.equal(
          animateCalls[0].keyframes[0].transform,
          "scale(0.92)",
          `${fixtureCase.id}: scale transform`,
        );
        assert.equal(
          animateCalls[0].options.duration,
          expected.durationMs,
          `${fixtureCase.id}: duration`,
        );
        break;
      case "viewTransition":
        assert.equal(
          viewTransitionCalls.length,
          1,
          `${fixtureCase.id}: expected one view transition`,
        );
        assert.equal(
          viewTransitionCalls[0].name,
          expected.viewTransitionName,
          `${fixtureCase.id}: view transition name`,
        );
        assert.equal(animateCalls.length, 0, `${fixtureCase.id}: expected no WAAPI animation`);
        break;
      case "custom":
        assert.deepEqual(customCalls, [expected.name], `${fixtureCase.id}: custom handler`);
        assert.equal(animateCalls.length, 0, `${fixtureCase.id}: expected no WAAPI animation`);
        break;
    }
    await act(async () => root.unmount());
    unmounted = true;
  } finally {
    if (originalAnimate === undefined) {
      delete (HTMLElement.prototype as any).animate;
    } else {
      (HTMLElement.prototype as any).animate = originalAnimate;
    }
    if (hadViewTransition) {
      (document as any).startViewTransition = originalViewTransition;
    } else {
      delete (document as any).startViewTransition;
    }
    if (root && !unmounted) {
      try {
        await act(async () => root.unmount());
      } catch {
        // Already unmounted.
      }
    }
  }
}

async function replayCases(
  cases: readonly FixtureCase[],
  mapping: Readonly<Record<string, ExpectedObservable>>,
): Promise<void> {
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
  }
  for (const fixtureCase of cases) {
    await replayCase(fixtureCase, mapping[fixtureCase.id]);
  }
}

describe("Next.js App Router transition conformance", () => {
  it("replays every fixture case through AppRouterTransitionBoundary", async () => {
    await replayCases(loadFixture().cases, EXPECTED);
  });

  it("fails when a fixture case has no mapping", async () => {
    const { push_fade: _removed, ...rest } = EXPECTED;
    void _removed;
    await assert.rejects(async () => {
      await replayCases(loadFixture().cases, rest);
    }, /push_fade/);
  });

  it("fails when the mapping contains an id that is not in the fixture", async () => {
    await assert.rejects(async () => {
      await replayCases(loadFixture().cases, { ...EXPECTED, unknown_mapping_id: none() });
    }, /unknown_mapping_id/);
  });

  it("fails when fixture case ids are duplicated or the fixture is empty", async () => {
    const cases = loadFixture().cases;
    await assert.rejects(async () => {
      await replayCases([cases[0], cases[0]], EXPECTED);
    }, /duplicate/);
    await assert.rejects(async () => {
      await replayCases([], EXPECTED);
    }, /empty/);
  });
});
