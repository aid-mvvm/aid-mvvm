import {
  planNavigationTransition,
  shouldAnimateSequence,
  type PlanNavigationTransitionOptions,
  type ResolvedNavigationTransition,
  type TransitionPlan,
} from "./transition.js";

export interface TransitionElementContext {
  plan: TransitionPlan;
  root: HTMLElement;
  outgoing: HTMLElement | null;
  incoming: HTMLElement;
  signal: AbortSignal;
}

export type CustomTransitionHandler = (
  context: TransitionElementContext,
) => void | Promise<void>;

export interface TransitionDiagnostics {
  sequenceId: number;
  frameCount: number;
  missedFrames: number;
  longTasks: number;
  budgetMisses: number;
  budgetMs: number;
  refreshAssumption: string;
  durationMs: number;
}

export interface TransitionDiagnosticsHandle {
  stop: () => TransitionDiagnostics;
}

export const FRAME_BUDGET_MS = 16.67;
export const REFRESH_ASSUMPTION = "60 Hz (16.67 ms per frame)";

interface ViewTransitionLike {
  finished: Promise<void>;
  ready: Promise<void>;
  updateCallbackDone: Promise<void>;
  skip?: () => void;
}

type StartViewTransitionFn = (
  callback: () => void | Promise<void>,
) => ViewTransitionLike;

function getStartViewTransition(): StartViewTransitionFn | undefined {
  if (typeof document === "undefined") return undefined;
  const fn = (document as unknown as { startViewTransition?: unknown })
    .startViewTransition;
  return typeof fn === "function"
    ? (fn as StartViewTransitionFn)
    : undefined;
}

export function planTransitionForBoundary(
  resolved: ResolvedNavigationTransition | null | undefined,
  options: PlanNavigationTransitionOptions & {
    customTransitions?: Record<string, CustomTransitionHandler>;
  } = {},
): TransitionPlan {
  return planNavigationTransition(resolved, {
    ...options,
    registeredCustomTransitions:
      options.registeredCustomTransitions ??
      (options.customTransitions ? Object.keys(options.customTransitions) : undefined),
  });
}

export function startTransitionDiagnostics(
  sequenceId: number,
): TransitionDiagnosticsHandle {
  let frameCount = 0;
  let missedFrames = 0;
  let budgetMisses = 0;
  let longTasks = 0;
  let lastTimestamp: number | null = null;
  let rafId: number | null = null;
  let stopped = false;
  const startedAt =
    typeof performance !== "undefined" ? performance.now() : Date.now();
  const observers: PerformanceObserver[] = [];

  const tick = (timestamp: number) => {
    if (stopped) return;
    frameCount += 1;
    if (lastTimestamp !== null) {
      const delta = timestamp - lastTimestamp;
      if (delta > FRAME_BUDGET_MS) budgetMisses += 1;
      if (delta > FRAME_BUDGET_MS * 1.5) missedFrames += 1;
    }
    lastTimestamp = timestamp;
    if (typeof requestAnimationFrame === "function") {
      rafId = requestAnimationFrame(tick);
    }
  };

  if (typeof requestAnimationFrame === "function") {
    rafId = requestAnimationFrame(tick);
  }

  if (typeof PerformanceObserver !== "undefined") {
    for (const entryType of ["longtask", "long-animation-frame"] as const) {
      try {
        const observer = new PerformanceObserver((list) => {
          longTasks += list.getEntries().length;
        });
        observer.observe({ entryTypes: [entryType] });
        observers.push(observer);
      } catch {
        // Entry type unavailable in this environment.
      }
    }
  }

  return {
    stop: () => {
      if (!stopped) {
        stopped = true;
        if (rafId !== null && typeof cancelAnimationFrame === "function") {
          cancelAnimationFrame(rafId);
        }
        for (const observer of observers) observer.disconnect();
      }
      const durationMs =
        (typeof performance !== "undefined" ? performance.now() : Date.now()) -
        startedAt;
      return {
        sequenceId,
        frameCount,
        missedFrames,
        longTasks,
        budgetMisses,
        budgetMs: FRAME_BUDGET_MS,
        refreshAssumption: REFRESH_ASSUMPTION,
        durationMs,
      };
    },
  };
}

export function keyframesForPlan(
  plan: TransitionPlan,
): Keyframe[] | null {
  const from: Keyframe = {};
  const to: Keyframe = {};
  switch (plan.motion) {
    case "slide": {
      const axis = plan.physicalSlide === "up" || plan.physicalSlide === "down" ? "Y" : "X";
      const sign =
        plan.physicalSlide === "right" || plan.physicalSlide === "down" ? 1 : -1;
      from.transform = `translate${axis}(${sign * 100}%)`;
      to.transform = "translate(0, 0)";
      from.opacity = "0.5";
      to.opacity = "1";
      break;
    }
    case "fade":
      from.opacity = "0";
      to.opacity = "1";
      break;
    case "scale":
      from.transform = "scale(0.92)";
      from.opacity = "0.5";
      to.transform = "scale(1)";
      to.opacity = "1";
      break;
    case "zoom":
      from.transform = "scale(0.8)";
      from.opacity = "0.5";
      to.transform = "scale(1)";
      to.opacity = "1";
      break;
    default:
      return null;
  }
  return [from, to];
}

export function cleanupTransitionElement(root: HTMLElement): void {
  root.style.removeProperty("view-transition-name");
  root.classList.remove(
    "aid-transition-slide",
    "aid-transition-fade",
    "aid-transition-scale",
    "aid-transition-zoom",
    "aid-transition-custom",
  );
}

export async function animateWithWebAnimations(
  root: HTMLElement,
  plan: TransitionPlan,
  signal: AbortSignal,
): Promise<void> {
  const keyframes = keyframesForPlan(plan);
  if (!keyframes || plan.durationMs <= 0) return;
  const animateFn = (root as HTMLElement & { animate?: unknown }).animate;
  if (typeof animateFn !== "function") {
    root.classList.add(`aid-transition-${plan.motion}`);
    await new Promise<void>((resolve) => {
      const timer = setTimeout(() => {
        cleanupTransitionElement(root);
        resolve();
      }, plan.durationMs);
      signal.addEventListener(
        "abort",
        () => {
          clearTimeout(timer);
          cleanupTransitionElement(root);
          resolve();
        },
        { once: true },
      );
    });
    return;
  }
  const animation = (animateFn as typeof root.animate).call(root, keyframes, {
    duration: plan.durationMs,
    easing: plan.easing,
    fill: "both",
  });
  const onAbort = () => animation.cancel();
  signal.addEventListener("abort", onAbort, { once: true });
  try {
    await animation.finished;
  } catch {
    // Cancelled or finished early; destination stays visible.
  } finally {
    signal.removeEventListener("abort", onAbort);
    cleanupTransitionElement(root);
  }
}

export async function runViewTransition(
  root: HTMLElement,
  plan: TransitionPlan,
  signal: AbortSignal,
): Promise<boolean> {
  const startViewTransition = getStartViewTransition();
  if (!startViewTransition) {
    return false;
  }
  const uniqueName = plan.viewTransitionName
    ? `${plan.viewTransitionName}--${plan.sequenceId}`
    : null;
  const apply = () => {
    if (uniqueName) root.style.setProperty("view-transition-name", uniqueName);
    root.classList.add(`aid-transition-${plan.motion}`);
  };
  const cleanup = () => cleanupTransitionElement(root);
  try {
    const transition = startViewTransition(apply);
    if (signal.aborted) {
      transition.skip?.();
      cleanup();
      return true;
    }
    signal.addEventListener("abort", () => transition.skip?.(), { once: true });
    await transition.finished;
  } catch {
    // Skipped / aborted / rejected: leave destination visible.
  } finally {
    cleanup();
  }
  return true;
}
