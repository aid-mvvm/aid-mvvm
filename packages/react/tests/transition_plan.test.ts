import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  planNavigationTransition,
  shouldAnimateSequence,
  type ResolvedNavigationTransition,
} from "../src/transition.js";

// Minimal expect() shim matching the assertions used below, backed by
// node:assert so this file runs under the Node test runner (no vitest).
function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function matchesObject(actual: unknown, expected: Record<string, unknown>): boolean {
  if (!isObject(actual)) return false;
  return Object.entries(expected).every(([key, expectedValue]) => {
    const actualValue = actual[key];
    if (isObject(expectedValue) && isObject(actualValue)) {
      return matchesObject(actualValue, expectedValue);
    }
    return Object.is(actualValue, expectedValue);
  });
}

function expect(actual: unknown) {
  return {
    toBe(expected: unknown): void {
      assert.strictEqual(actual, expected);
    },
    toEqual(expected: unknown): void {
      assert.deepStrictEqual(actual, expected);
    },
    toMatchObject(expected: Record<string, unknown>): void {
      assert.ok(
        matchesObject(actual, expected),
        `expected ${JSON.stringify(actual)} to match object ${JSON.stringify(expected)}`,
      );
    },
  };
}

function resolved(
  overrides: Partial<ResolvedNavigationTransition> & {
    kind?: ResolvedNavigationTransition["kind"]["kind"];
    direction?: ResolvedNavigationTransition["direction"]["kind"];
  } = {},
): ResolvedNavigationTransition {
  const { kind = "push", direction = "forward", ...rest } = overrides;
  return {
    sequence_id: 1,
    kind: { kind },
    transition: { kind: "platform_default" },
    direction: { kind: direction },
    modal_presentation: null,
    ...rest,
  };
}

const duration = (duration_ms: number) => ({
  kind: "duration" as const,
  duration_ms,
  easing: { kind: "ease_out" as const },
});

describe("planNavigationTransition platform defaults", () => {
  it("plans a push as a trailing slide in LTR", () => {
    const plan = planNavigationTransition(resolved({ kind: "push", direction: "forward" }));
    expect(plan).toMatchObject({
      sequenceId: 1,
      animate: true,
      motion: "slide",
      slideDirection: "trailing",
      physicalSlide: "right",
      durationMs: 300,
      easing: "ease-in-out",
    });
  });

  it("plans a push with reverse direction as a leading slide", () => {
    const plan = planNavigationTransition(resolved({ kind: "push", direction: "reverse" }));
    expect(plan.slideDirection).toBe("leading");
    expect(plan.physicalSlide).toBe("left");
  });

  it("plans a pop as a leading slide", () => {
    const plan = planNavigationTransition(resolved({ kind: "pop" }));
    expect(plan).toMatchObject({ animate: true, motion: "slide", slideDirection: "leading", physicalSlide: "left" });
  });

  it("plans pop_to_root and pop_to_depth as leading slides", () => {
    expect(planNavigationTransition(resolved({ kind: "pop_to_root" })).slideDirection).toBe("leading");
    expect(planNavigationTransition(resolved({ kind: "pop_to_depth" })).slideDirection).toBe("leading");
  });

  it("plans present_modal as a trailing slide and dismiss_modal as leading", () => {
    expect(planNavigationTransition(resolved({ kind: "present_modal" })).slideDirection).toBe("trailing");
    expect(planNavigationTransition(resolved({ kind: "dismiss_modal" })).slideDirection).toBe("leading");
    expect(planNavigationTransition(resolved({ kind: "dismiss_all_modals" })).slideDirection).toBe("leading");
  });

  it("plans replace and reset as crossfades", () => {
    for (const kind of ["replace", "reset"] as const) {
      const plan = planNavigationTransition(resolved({ kind }));
      expect(plan).toMatchObject({ animate: true, motion: "fade", slideDirection: null, physicalSlide: null });
    }
  });

  it("plans a fixed tab switch as none", () => {
    const plan = planNavigationTransition(resolved({ kind: "switch_tab" }));
    expect(plan).toMatchObject({ animate: false, motion: "none", durationMs: 0 });
  });

  it("plans document-tab open as slide, close as leading slide, select as none, and reorder as fade", () => {
    expect(planNavigationTransition(resolved({ kind: "document_tab_open" }))).toMatchObject({ motion: "slide", slideDirection: "trailing" });
    expect(planNavigationTransition(resolved({ kind: "document_tab_close" }))).toMatchObject({ motion: "slide", slideDirection: "leading" });
    expect(planNavigationTransition(resolved({ kind: "document_tab_select" }))).toMatchObject({ animate: false, motion: "none" });
    expect(planNavigationTransition(resolved({ kind: "document_tab_reorder" }))).toMatchObject({ animate: true, motion: "fade" });
  });

  it("does not animate deep_link or restore", () => {
    for (const kind of ["deep_link", "restore"] as const) {
      expect(planNavigationTransition(resolved({ kind }))).toMatchObject({ animate: false, motion: "none" });
    }
  });

  it("does not animate initial or hydration renders", () => {
    expect(planNavigationTransition(resolved(), { initial: true })).toMatchObject({ animate: false, motion: "none" });
    expect(planNavigationTransition(resolved(), { hydration: true })).toMatchObject({ animate: false, motion: "none" });
  });

  it("does not animate a missing resolved transition", () => {
    expect(planNavigationTransition(null)).toMatchObject({ animate: false, motion: "none", sequenceId: 0 });
    expect(planNavigationTransition(undefined)).toMatchObject({ animate: false, motion: "none" });
  });

  it("does not animate an explicit none transition", () => {
    const plan = planNavigationTransition(resolved({ transition: { kind: "none" } }));
    expect(plan).toMatchObject({ animate: false, motion: "none" });
  });
});

describe("planNavigationTransition slide directions and RTL", () => {
  it("maps all four explicit slide directions in LTR", () => {
    const cases = [
      ["leading", "left"],
      ["trailing", "right"],
      ["up", "up"],
      ["down", "down"],
    ] as const;
    for (const [slideDirection, physicalSlide] of cases) {
      const plan = planNavigationTransition(
        resolved({ transition: { kind: "slide", direction: { kind: slideDirection }, timing: duration(200) } }),
      );
      expect(plan).toMatchObject({ motion: "slide", slideDirection, physicalSlide, durationMs: 200, easing: "ease-out" });
    }
  });

  it("swaps leading and trailing physical slides in RTL but keeps up and down", () => {
    const make = (slideDirection: "leading" | "trailing" | "up" | "down") =>
      planNavigationTransition(
        resolved({ transition: { kind: "slide", direction: { kind: slideDirection }, timing: duration(200) } }),
        { rtl: true },
      );
    expect(make("leading").physicalSlide).toBe("right");
    expect(make("trailing").physicalSlide).toBe("left");
    expect(make("up").physicalSlide).toBe("up");
    expect(make("down").physicalSlide).toBe("down");
  });

  it("swaps a platform-default push physical slide in RTL", () => {
    const plan = planNavigationTransition(resolved({ kind: "push" }), { rtl: true });
    expect(plan).toMatchObject({ slideDirection: "trailing", physicalSlide: "left" });
  });

  it("reverses the slide direction for browser back", () => {
    const plan = planNavigationTransition(resolved({ kind: "push" }), { browserBack: true });
    expect(plan).toMatchObject({ motion: "slide", slideDirection: "leading", physicalSlide: "left" });
    const explicit = planNavigationTransition(
      resolved({ transition: { kind: "slide", direction: { kind: "up" }, timing: duration(200) } }),
      { browserBack: true },
    );
    expect(explicit.slideDirection).toBe("down");
  });
});

describe("planNavigationTransition explicit transitions", () => {
  it("plans fade and scale with duration timing", () => {
    expect(planNavigationTransition(resolved({ transition: { kind: "fade", timing: duration(120) } }))).toMatchObject({ motion: "fade", durationMs: 120, easing: "ease-out" });
    expect(planNavigationTransition(resolved({ transition: { kind: "scale", timing: duration(180) } }))).toMatchObject({ motion: "scale", durationMs: 180 });
  });

  it("uses response_ms as durationMs for spring timing", () => {
    const plan = planNavigationTransition(
      resolved({ transition: { kind: "scale", timing: { kind: "spring", response_ms: 250, damping_ratio_bps: 10000 } } }),
    );
    expect(plan.durationMs).toBe(250);
  });

  it("plans zoom with a sanitized view transition name when the source is present", () => {
    const plan = planNavigationTransition(
      resolved({ transition: { kind: "zoom", element_key: "hero image!", timing: duration(300) } }),
      { sourceElementPresent: true },
    );
    expect(plan).toMatchObject({ motion: "zoom", viewTransitionName: "aid-vt-hero-image-" });
  });

  it("falls back to the default push slide when the zoom source is missing", () => {
    const plan = planNavigationTransition(
      resolved({ kind: "push", transition: { kind: "zoom", element_key: "hero", timing: duration(300) } }),
      { sourceElementPresent: false },
    );
    expect(plan).toMatchObject({ motion: "slide", slideDirection: "trailing", viewTransitionName: null });
  });

  it("falls back to the default pop slide when the zoom source is missing on pop", () => {
    const plan = planNavigationTransition(
      resolved({ kind: "pop", transition: { kind: "zoom", element_key: "hero", timing: duration(300) } }),
      { sourceElementPresent: false },
    );
    expect(plan).toMatchObject({ motion: "slide", slideDirection: "leading" });
  });

  it("copies modalPresentation", () => {
    const plan = planNavigationTransition(
      resolved({ modal_presentation: { kind: "configured_sheet", detents: [{ kind: "medium" }], interactive_dismiss: true } }),
    );
    expect(plan.modalPresentation).toEqual({ kind: "configured_sheet", detents: [{ kind: "medium" }], interactive_dismiss: true });
  });
});

describe("planNavigationTransition custom transitions", () => {
  const custom = {
    kind: "custom" as const,
    name: "morph",
    fallback: { kind: "fade" as const },
    timing: duration(220),
  };

  it("plans a registered custom transition as custom", () => {
    const plan = planNavigationTransition(resolved({ transition: custom }), {
      registeredCustomTransitions: ["morph"],
    });
    expect(plan).toMatchObject({ motion: "custom", customName: "morph", usedFallback: false, durationMs: 220 });
  });

  it("uses the fallback and marks usedFallback for an unregistered custom transition", () => {
    const plan = planNavigationTransition(resolved({ transition: custom }), {
      registeredCustomTransitions: [],
    });
    expect(plan).toMatchObject({ motion: "fade", customName: null, usedFallback: true });
  });

  it("falls back to a default slide when a custom zoom fallback source is missing", () => {
    const plan = planNavigationTransition(
      resolved({
        kind: "push",
        transition: {
          kind: "custom",
          name: "morph",
          fallback: { kind: "zoom", element_key: "hero" },
          timing: duration(300),
        },
      }),
      { sourceElementPresent: false },
    );
    expect(plan).toMatchObject({ motion: "slide", slideDirection: "trailing", usedFallback: true });
  });
});

describe("planNavigationTransition reduced motion", () => {
  it("replaces a slide with a fade capped at 150 ms", () => {
    const plan = planNavigationTransition(
      resolved({ transition: { kind: "slide", direction: { kind: "trailing" }, timing: duration(400) } }),
      { reducedMotion: true },
    );
    expect(plan).toMatchObject({ motion: "fade", slideDirection: null, durationMs: 150, easing: "ease-in-out" });
  });

  it("replaces platform-default movement with a fade capped at 150 ms", () => {
    const plan = planNavigationTransition(resolved({ kind: "push" }), { reducedMotion: true });
    expect(plan).toMatchObject({ motion: "fade", durationMs: 150 });
  });

  it("leaves none unchanged under reduced motion", () => {
    const plan = planNavigationTransition(resolved({ transition: { kind: "none" } }), { reducedMotion: true });
    expect(plan).toMatchObject({ animate: false, motion: "none", durationMs: 0 });
  });

  it("caps a fade duration at 150 ms under reduced motion", () => {
    const plan = planNavigationTransition(
      resolved({ transition: { kind: "fade", timing: duration(500) } }),
      { reducedMotion: true },
    );
    expect(plan).toMatchObject({ motion: "fade", durationMs: 150 });
  });

  it("delegates to resolveReducedMotion when provided", () => {
    const plan = planNavigationTransition(resolved({ kind: "push" }), {
      reducedMotion: true,
      resolveReducedMotion: (r) => ({
        ...r,
        transition: { kind: "fade", timing: duration(100) },
      }),
    });
    expect(plan).toMatchObject({ motion: "fade", durationMs: 100 });
  });
});

describe("shouldAnimateSequence", () => {
  it("animates only once per sequence id", () => {
    expect(shouldAnimateSequence(1, null)).toBe(true);
    expect(shouldAnimateSequence(1, 1)).toBe(false);
    expect(shouldAnimateSequence(2, 1)).toBe(true);
  });
});
