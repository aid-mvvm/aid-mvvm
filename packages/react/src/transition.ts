export type SlideDirectionKind = "leading" | "trailing" | "up" | "down";

export interface SlideDirection {
  kind: SlideDirectionKind;
}

export type TransitionEasingKind = "linear" | "ease_in" | "ease_out" | "ease_in_out";

export interface TransitionEasing {
  kind: TransitionEasingKind;
}

export type TransitionTiming =
  | { kind: "platform_default" }
  | { kind: "duration"; duration_ms: number; easing: TransitionEasing }
  | { kind: "spring"; response_ms: number; damping_ratio_bps: number };

export type BuiltInTransition =
  | { kind: "platform_default" }
  | { kind: "none" }
  | { kind: "slide"; direction: SlideDirection }
  | { kind: "fade" }
  | { kind: "scale" }
  | { kind: "zoom"; element_key: string };

export type NavigationTransition =
  | { kind: "platform_default" }
  | { kind: "none" }
  | { kind: "slide"; direction: SlideDirection; timing: TransitionTiming }
  | { kind: "fade"; timing: TransitionTiming }
  | { kind: "scale"; timing: TransitionTiming }
  | { kind: "zoom"; element_key: string; timing: TransitionTiming }
  | {
      kind: "custom";
      name: string;
      fallback: BuiltInTransition;
      timing: TransitionTiming;
    };

export type SheetDetent =
  | { kind: "medium" }
  | { kind: "large" }
  | { kind: "fraction"; basis_points: number }
  | { kind: "fixed_height"; points: number };

export type ModalPresentation =
  | { kind: "sheet" }
  | { kind: "full_screen" }
  | { kind: "configured_sheet"; detents: SheetDetent[]; interactive_dismiss: boolean }
  | {
      kind: "popover";
      anchor_key: string;
      adaptive_fallback: { kind: "sheet" | "full_screen" | "alert" };
    }
  | { kind: "alert" };

export type NavigationTransitionKind =
  | "push"
  | "pop"
  | "pop_to_root"
  | "pop_to_depth"
  | "replace"
  | "reset"
  | "present_modal"
  | "dismiss_modal"
  | "dismiss_all_modals"
  | "switch_tab"
  | "document_tab_open"
  | "document_tab_close"
  | "document_tab_reorder"
  | "document_tab_select"
  | "deep_link"
  | "restore";

export interface NavigationTransitionKindValue {
  kind: NavigationTransitionKind;
}

export type TransitionDirectionKind = "forward" | "reverse" | "neutral";

export interface TransitionDirection {
  kind: TransitionDirectionKind;
}

export interface ResolvedNavigationTransition {
  sequence_id: number;
  kind: NavigationTransitionKindValue;
  transition: NavigationTransition;
  direction: TransitionDirection;
  modal_presentation?: ModalPresentation | null;
}

export type TransitionMotion =
  | "none"
  | "slide"
  | "fade"
  | "scale"
  | "zoom"
  | "custom";

export type PhysicalSlide = "left" | "right" | "up" | "down";

export interface TransitionPlan {
  sequenceId: number;
  animate: boolean;
  motion: TransitionMotion;
  slideDirection: SlideDirectionKind | null;
  physicalSlide: PhysicalSlide | null;
  durationMs: number;
  easing: string;
  customName: string | null;
  usedFallback: boolean;
  modalPresentation: ModalPresentation | null;
  viewTransitionName: string | null;
}

export interface PlanNavigationTransitionOptions {
  rtl?: boolean;
  reducedMotion?: boolean;
  initial?: boolean;
  hydration?: boolean;
  browserBack?: boolean;
  sourceElementPresent?: boolean;
  registeredCustomTransitions?: readonly string[];
  resolveReducedMotion?: (
    resolved: ResolvedNavigationTransition,
    reducedMotion: boolean,
  ) => ResolvedNavigationTransition;
}

const PLATFORM_DEFAULT_DURATION_MS = 300;
const REDUCED_MOTION_MAX_DURATION_MS = 150;
const DEFAULT_EASING = "ease-in-out";

const PUSH_LIKE_KINDS: ReadonlySet<NavigationTransitionKind> = new Set([
  "push",
  "present_modal",
  "document_tab_open",
]);

const POP_LIKE_KINDS: ReadonlySet<NavigationTransitionKind> = new Set([
  "pop",
  "pop_to_root",
  "pop_to_depth",
  "dismiss_modal",
  "dismiss_all_modals",
  "document_tab_close",
]);

function easingToCss(easing: TransitionEasing): string {
  switch (easing.kind) {
    case "linear":
      return "linear";
    case "ease_in":
      return "ease-in";
    case "ease_out":
      return "ease-out";
    case "ease_in_out":
      return "ease-in-out";
  }
}

function timingToDurationAndEasing(timing: TransitionTiming | undefined): {
  durationMs: number;
  easing: string;
} {
  if (!timing || timing.kind === "platform_default") {
    return { durationMs: PLATFORM_DEFAULT_DURATION_MS, easing: DEFAULT_EASING };
  }
  if (timing.kind === "duration") {
    return { durationMs: timing.duration_ms, easing: easingToCss(timing.easing) };
  }
  return { durationMs: timing.response_ms, easing: DEFAULT_EASING };
}

function reverseSlideDirection(direction: SlideDirectionKind): SlideDirectionKind {
  switch (direction) {
    case "leading":
      return "trailing";
    case "trailing":
      return "leading";
    case "up":
      return "down";
    case "down":
      return "up";
  }
}

function physicalSlideFor(
  direction: SlideDirectionKind | null,
  rtl: boolean,
): PhysicalSlide | null {
  if (!direction) return null;
  switch (direction) {
    case "leading":
      return rtl ? "right" : "left";
    case "trailing":
      return rtl ? "left" : "right";
    case "up":
      return "up";
    case "down":
      return "down";
  }
}

function defaultSlideDirection(
  kind: NavigationTransitionKind,
  direction: TransitionDirection,
): SlideDirectionKind {
  if (POP_LIKE_KINDS.has(kind)) return "leading";
  if (PUSH_LIKE_KINDS.has(kind)) {
    return direction.kind === "forward" ? "trailing" : "leading";
  }
  return direction.kind === "forward" ? "trailing" : "leading";
}

function viewTransitionNameFor(elementKey: string): string {
  const sanitized = elementKey.replace(/[^A-Za-z0-9_-]/g, "-");
  return `aid-vt-${sanitized}`;
}

function copyModalPresentation(
  presentation: ModalPresentation | null | undefined,
): ModalPresentation | null {
  if (!presentation) return null;
  return JSON.parse(JSON.stringify(presentation)) as ModalPresentation;
}

interface PlanDraft {
  animate: boolean;
  motion: TransitionMotion;
  slideDirection: SlideDirectionKind | null;
  durationMs: number;
  easing: string;
  customName: string | null;
  usedFallback: boolean;
  viewTransitionName: string | null;
}

function noneDraft(usedFallback = false): PlanDraft {
  return {
    animate: false,
    motion: "none",
    slideDirection: null,
    durationMs: 0,
    easing: DEFAULT_EASING,
    customName: null,
    usedFallback,
    viewTransitionName: null,
  };
}

function slideDraft(
  direction: SlideDirectionKind,
  timing: TransitionTiming | undefined,
  usedFallback = false,
): PlanDraft {
  const { durationMs, easing } = timingToDurationAndEasing(timing);
  return {
    animate: true,
    motion: "slide",
    slideDirection: direction,
    durationMs,
    easing,
    customName: null,
    usedFallback,
    viewTransitionName: null,
  };
}

function platformDefaultDraft(
  kind: NavigationTransitionKind,
  direction: TransitionDirection,
  timing: TransitionTiming | undefined,
  usedFallback = false,
): PlanDraft {
  if (PUSH_LIKE_KINDS.has(kind)) {
    return slideDraft(defaultSlideDirection(kind, direction), timing, usedFallback);
  }
  if (POP_LIKE_KINDS.has(kind)) {
    return slideDraft("leading", timing, usedFallback);
  }
  if (kind === "replace" || kind === "reset" || kind === "document_tab_reorder") {
    const { durationMs, easing } = timingToDurationAndEasing(timing);
    return {
      animate: true,
      motion: "fade",
      slideDirection: null,
      durationMs,
      easing,
      customName: null,
      usedFallback,
      viewTransitionName: null,
    };
  }
  // switch_tab, document_tab_select, and any other non-moving kinds.
  return noneDraft(usedFallback);
}

function planBuiltIn(
  fallback: BuiltInTransition,
  kind: NavigationTransitionKind,
  direction: TransitionDirection,
  timing: TransitionTiming | undefined,
  options: PlanNavigationTransitionOptions,
  usedFallback: boolean,
): PlanDraft {
  switch (fallback.kind) {
    case "platform_default":
      return platformDefaultDraft(kind, direction, timing, usedFallback);
    case "none":
      return noneDraft(usedFallback);
    case "slide":
      return slideDraft(fallback.direction.kind, timing, usedFallback);
    case "fade": {
      const { durationMs, easing } = timingToDurationAndEasing(timing);
      return {
        animate: true,
        motion: "fade",
        slideDirection: null,
        durationMs,
        easing,
        customName: null,
        usedFallback,
        viewTransitionName: null,
      };
    }
    case "scale": {
      const { durationMs, easing } = timingToDurationAndEasing(timing);
      return {
        animate: true,
        motion: "scale",
        slideDirection: null,
        durationMs,
        easing,
        customName: null,
        usedFallback,
        viewTransitionName: null,
      };
    }
    case "zoom":
      if (options.sourceElementPresent === false) {
        return slideDraft(defaultSlideDirection(kind, direction), timing, usedFallback);
      }
      return {
        animate: true,
        motion: "zoom",
        slideDirection: null,
        durationMs: timingToDurationAndEasing(timing).durationMs,
        easing: timingToDurationAndEasing(timing).easing,
        customName: null,
        usedFallback,
        viewTransitionName: viewTransitionNameFor(fallback.element_key),
      };
  }
}

function planTransition(
  transition: NavigationTransition,
  kind: NavigationTransitionKind,
  direction: TransitionDirection,
  options: PlanNavigationTransitionOptions,
): PlanDraft {
  switch (transition.kind) {
    case "platform_default":
      return platformDefaultDraft(kind, direction, undefined, false);
    case "none":
      return noneDraft();
    case "slide":
      return slideDraft(transition.direction.kind, transition.timing, false);
    case "fade": {
      const { durationMs, easing } = timingToDurationAndEasing(transition.timing);
      return {
        animate: true,
        motion: "fade",
        slideDirection: null,
        durationMs,
        easing,
        customName: null,
        usedFallback: false,
        viewTransitionName: null,
      };
    }
    case "scale": {
      const { durationMs, easing } = timingToDurationAndEasing(transition.timing);
      return {
        animate: true,
        motion: "scale",
        slideDirection: null,
        durationMs,
        easing,
        customName: null,
        usedFallback: false,
        viewTransitionName: null,
      };
    }
    case "zoom":
      if (options.sourceElementPresent === false) {
        return slideDraft(defaultSlideDirection(kind, direction), transition.timing, false);
      }
      return {
        animate: true,
        motion: "zoom",
        slideDirection: null,
        durationMs: timingToDurationAndEasing(transition.timing).durationMs,
        easing: timingToDurationAndEasing(transition.timing).easing,
        customName: null,
        usedFallback: false,
        viewTransitionName: viewTransitionNameFor(transition.element_key),
      };
    case "custom": {
      const registered = options.registeredCustomTransitions?.includes(transition.name) ?? false;
      if (registered) {
        const { durationMs, easing } = timingToDurationAndEasing(transition.timing);
        return {
          animate: true,
          motion: "custom",
          slideDirection: null,
          durationMs,
          easing,
          customName: transition.name,
          usedFallback: false,
          viewTransitionName: null,
        };
      }
      return planBuiltIn(
        transition.fallback,
        kind,
        direction,
        transition.timing,
        options,
        true,
      );
    }
  }
}

export function planNavigationTransition(
  resolved: ResolvedNavigationTransition | null | undefined,
  options: PlanNavigationTransitionOptions = {},
): TransitionPlan {
  if (!resolved) {
    return {
      sequenceId: 0,
      animate: false,
      motion: "none",
      slideDirection: null,
      physicalSlide: null,
      durationMs: 0,
      easing: DEFAULT_EASING,
      customName: null,
      usedFallback: false,
      modalPresentation: null,
      viewTransitionName: null,
    };
  }

  let effective = resolved;
  if (options.resolveReducedMotion) {
    effective = options.resolveReducedMotion(resolved, options.reducedMotion ?? false);
  }

  const kind = effective.kind?.kind;
  const direction = effective.direction ?? { kind: "forward" as const };
  const modalPresentation = copyModalPresentation(effective.modal_presentation);

  const suppressed =
    options.initial === true ||
    options.hydration === true ||
    kind === "deep_link" ||
    kind === "restore" ||
    !effective.transition;

  if (suppressed) {
    return {
      sequenceId: effective.sequence_id ?? 0,
      animate: false,
      motion: "none",
      slideDirection: null,
      physicalSlide: null,
      durationMs: 0,
      easing: DEFAULT_EASING,
      customName: null,
      usedFallback: false,
      modalPresentation,
      viewTransitionName: null,
    };
  }

  let draft = planTransition(effective.transition, kind, direction, options);

  if (options.browserBack && draft.motion === "slide" && draft.slideDirection) {
    draft = { ...draft, slideDirection: reverseSlideDirection(draft.slideDirection) };
  }

  if (options.reducedMotion && draft.animate && draft.motion !== "none") {
    const moves =
      draft.motion === "slide" ||
      draft.motion === "scale" ||
      draft.motion === "zoom" ||
      draft.motion === "custom";
    const capped = draft.durationMs > REDUCED_MOTION_MAX_DURATION_MS;
    draft = {
      ...draft,
      motion: moves ? "fade" : draft.motion,
      slideDirection: moves ? null : draft.slideDirection,
      viewTransitionName: moves ? null : draft.viewTransitionName,
      durationMs: Math.min(draft.durationMs, REDUCED_MOTION_MAX_DURATION_MS),
      easing: capped ? DEFAULT_EASING : draft.easing,
    };
  }

  return {
    sequenceId: effective.sequence_id ?? 0,
    animate: draft.animate,
    motion: draft.motion,
    slideDirection: draft.slideDirection,
    physicalSlide: physicalSlideFor(draft.slideDirection, options.rtl ?? false),
    durationMs: draft.durationMs,
    easing: draft.easing,
    customName: draft.customName,
    usedFallback: draft.usedFallback,
    modalPresentation,
    viewTransitionName: draft.viewTransitionName,
  };
}

export function shouldAnimateSequence(
  sequenceId: number,
  lastAnimatedSequenceId: number | null | undefined,
): boolean {
  return sequenceId !== lastAnimatedSequenceId;
}
