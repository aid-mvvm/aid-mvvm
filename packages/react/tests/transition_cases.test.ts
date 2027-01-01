import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  planNavigationTransition,
  type NavigationTransition,
  type NavigationTransitionKind,
  type ResolvedNavigationTransition,
  type TransitionDirection,
} from "../src/transition.js";

const durationTiming = {
  kind: "duration" as const,
  duration_ms: 300,
  easing: { kind: "ease_in_out" as const },
};

function resolved(
  kind: NavigationTransitionKind,
  transition: NavigationTransition,
  options: {
    direction?: TransitionDirection["kind"];
    sequenceId?: number;
    modalPresentation?: ResolvedNavigationTransition["modal_presentation"];
  } = {},
): ResolvedNavigationTransition {
  return {
    sequence_id: options.sequenceId ?? 1,
    kind: { kind },
    transition,
    direction: { kind: options.direction ?? "forward" },
    modal_presentation: options.modalPresentation ?? null,
  };
}

function slide(direction: "leading" | "trailing" | "up" | "down") {
  return { kind: "slide" as const, direction: { kind: direction }, timing: durationTiming };
}

describe("planNavigationTransition", () => {
  it("push uses a trailing slide", () => {
    const plan = planNavigationTransition(resolved("push", { kind: "platform_default" }));
    assert.equal(plan.animate, true);
    assert.equal(plan.motion, "slide");
    assert.equal(plan.slideDirection, "trailing");
    assert.equal(plan.physicalSlide, "right");
  });

  it("pop uses a leading slide", () => {
    const plan = planNavigationTransition(resolved("pop", { kind: "platform_default" }));
    assert.equal(plan.animate, true);
    assert.equal(plan.motion, "slide");
    assert.equal(plan.slideDirection, "leading");
    assert.equal(plan.physicalSlide, "left");
  });

  it("preserves every explicit slide direction", () => {
    const expected: Record<string, string | null> = {
      leading: "left",
      trailing: "right",
      up: "up",
      down: "down",
    };
    for (const direction of ["leading", "trailing", "up", "down"] as const) {
      const plan = planNavigationTransition(resolved("push", slide(direction)));
      assert.equal(plan.motion, "slide");
      assert.equal(plan.slideDirection, direction);
      assert.equal(plan.physicalSlide, expected[direction]);
    }
  });

  it("fades and scales with declared timing", () => {
    const fade = planNavigationTransition(resolved("push", { kind: "fade", timing: durationTiming }));
    assert.equal(fade.motion, "fade");
    assert.equal(fade.durationMs, 300);
    assert.equal(fade.easing, "ease-in-out");

    const scale = planNavigationTransition(resolved("push", { kind: "scale", timing: durationTiming }));
    assert.equal(scale.motion, "scale");
    assert.equal(scale.durationMs, 300);
  });

  it("preserves modal presentation on the plan", () => {
    const presentations: NonNullable<ResolvedNavigationTransition["modal_presentation"]>[] = [
      { kind: "sheet" },
      { kind: "full_screen" },
      { kind: "popover", anchor_key: "anchor-1", adaptive_fallback: { kind: "sheet" } },
      { kind: "alert" },
    ];
    for (const modalPresentation of presentations) {
      const plan = planNavigationTransition(
        resolved("present_modal", { kind: "platform_default" }, { modalPresentation }),
      );
      assert.deepEqual(plan.modalPresentation, modalPresentation);
    }
  });

  it("does not animate a fixed tab switch", () => {
    const plan = planNavigationTransition(resolved("switch_tab", { kind: "platform_default" }));
    assert.equal(plan.animate, false);
    assert.equal(plan.motion, "none");
  });

  it("animates document-tab open and close as slides", () => {
    const open = planNavigationTransition(resolved("document_tab_open", { kind: "platform_default" }));
    assert.equal(open.motion, "slide");
    assert.equal(open.slideDirection, "trailing");

    const close = planNavigationTransition(resolved("document_tab_close", { kind: "platform_default" }));
    assert.equal(close.motion, "slide");
    assert.equal(close.slideDirection, "leading");
  });

  it("does not animate document-tab select and crossfades reorder", () => {
    const select = planNavigationTransition(resolved("document_tab_select", { kind: "platform_default" }));
    assert.equal(select.animate, false);
    assert.equal(select.motion, "none");

    const reorder = planNavigationTransition(resolved("document_tab_reorder", { kind: "platform_default" }));
    assert.equal(reorder.motion, "fade");
  });

  it("crossfades replace and reset", () => {
    assert.equal(planNavigationTransition(resolved("replace", { kind: "platform_default" })).motion, "fade");
    assert.equal(planNavigationTransition(resolved("reset", { kind: "platform_default" })).motion, "fade");
  });

  it("zooms with a present source and falls back to a slide without one", () => {
    const zoom = { kind: "zoom" as const, element_key: "item-1", timing: durationTiming };
    const present = planNavigationTransition(resolved("push", zoom));
    assert.equal(present.motion, "zoom");
    assert.equal(present.viewTransitionName, "aid-vt-item-1");

    const missing = planNavigationTransition(resolved("push", zoom), { sourceElementPresent: false });
    assert.equal(missing.motion, "slide");
    assert.equal(missing.slideDirection, "trailing");
    assert.equal(missing.viewTransitionName, null);
  });

  it("does not animate deep links or restores", () => {
    for (const kind of ["deep_link", "restore"] as const) {
      const plan = planNavigationTransition(resolved(kind, { kind: "platform_default" }));
      assert.equal(plan.animate, false);
      assert.equal(plan.motion, "none");
    }
  });

  it("uses registered custom transitions and falls back for unregistered ones", () => {
    const custom = {
      kind: "custom" as const,
      name: "my-transition",
      fallback: { kind: "fade" as const },
      timing: durationTiming,
    };
    const registered = planNavigationTransition(resolved("push", custom), {
      registeredCustomTransitions: ["my-transition"],
    });
    assert.equal(registered.motion, "custom");
    assert.equal(registered.customName, "my-transition");
    assert.equal(registered.usedFallback, false);

    const unregistered = planNavigationTransition(resolved("push", custom));
    assert.equal(unregistered.motion, "fade");
    assert.equal(unregistered.usedFallback, true);
  });

  it("reduces motion to a capped fade", () => {
    const plan = planNavigationTransition(resolved("push", slide("trailing")), { reducedMotion: true });
    assert.equal(plan.motion, "fade");
    assert.equal(plan.slideDirection, null);
    assert.ok(plan.durationMs <= 150);
  });

  it("mirrors physical slide direction in RTL", () => {
    const push = planNavigationTransition(resolved("push", { kind: "platform_default" }), { rtl: true });
    assert.equal(push.slideDirection, "trailing");
    assert.equal(push.physicalSlide, "left");

    const pop = planNavigationTransition(resolved("pop", { kind: "platform_default" }), { rtl: true });
    assert.equal(pop.slideDirection, "leading");
    assert.equal(pop.physicalSlide, "right");
  });

  it("reverses slide direction for browser back", () => {
    const plan = planNavigationTransition(resolved("push", slide("trailing")), { browserBack: true });
    assert.equal(plan.motion, "slide");
    assert.equal(plan.slideDirection, "leading");
  });
});
