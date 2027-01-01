import {
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  planNavigationTransition,
  shouldAnimateSequence,
  type ResolvedNavigationTransition,
} from "./transition.js";
import {
  animateWithWebAnimations,
  cleanupTransitionElement,
  runViewTransition,
  startTransitionDiagnostics,
  type CustomTransitionHandler,
  type TransitionDiagnostics,
} from "./transition_runner.js";

export type { CustomTransitionHandler, TransitionDiagnostics } from "./transition_runner.js";

export interface NavigationTransitionBoundaryProps {
  resolved: ResolvedNavigationTransition | null | undefined;
  enabled?: boolean;
  rtl?: boolean;
  initial?: boolean;
  hydration?: boolean;
  browserBack?: boolean;
  sourceElementPresent?: boolean;
  reducedMotion?: boolean;
  resolveReducedMotion?: (
    resolved: ResolvedNavigationTransition,
    reducedMotion: boolean,
  ) => ResolvedNavigationTransition;
  customTransitions?: Record<string, CustomTransitionHandler>;
  diagnostics?: boolean;
  onDiagnostics?: (report: TransitionDiagnostics) => void;
  waitForDestination?: () => Promise<void>;
  children: ReactNode;
}

export function NavigationTransitionBoundary({
  resolved,
  enabled = true,
  rtl,
  initial,
  hydration,
  browserBack,
  sourceElementPresent,
  reducedMotion: reducedMotionProp,
  resolveReducedMotion,
  customTransitions,
  diagnostics = false,
  onDiagnostics,
  waitForDestination,
  children,
}: NavigationTransitionBoundaryProps) {
  const rootRef = useRef<HTMLDivElement | null>(null);
  const lastAnimatedRef = useRef<number | null>(null);
  const inFlightRef = useRef(false);
  const runRef = useRef(0);
  const [mounted, setMounted] = useState(false);
  const [detectedRtl, setDetectedRtl] = useState(false);
  const [detectedReducedMotion, setDetectedReducedMotion] = useState(false);

  useEffect(() => setMounted(true), []);

  useEffect(() => {
    if (typeof document !== "undefined") {
      setDetectedRtl(document.documentElement?.getAttribute("dir") === "rtl");
    }
  }, []);

  useEffect(() => {
    if (reducedMotionProp !== undefined || typeof window === "undefined") return;
    const query = "(prefers-reduced-motion: reduce)";
    const media = window.matchMedia(query);
    setDetectedReducedMotion(media.matches);
    const onChange = (event: MediaQueryListEvent) => setDetectedReducedMotion(event.matches);
    media.addEventListener?.("change", onChange);
    return () => media.removeEventListener?.("change", onChange);
  }, [reducedMotionProp]);

  useEffect(() => {
    if (!mounted || !enabled || !resolved) return;
    const sequenceId = resolved.sequence_id;
    if (!shouldAnimateSequence(sequenceId, lastAnimatedRef.current)) return;
    if (inFlightRef.current) return;

    const plan = planNavigationTransition(resolved, {
      rtl: rtl ?? detectedRtl,
      reducedMotion: reducedMotionProp ?? detectedReducedMotion,
      initial,
      hydration,
      browserBack,
      sourceElementPresent,
      resolveReducedMotion,
      registeredCustomTransitions: customTransitions
        ? Object.keys(customTransitions)
        : undefined,
    });
    if (!plan.animate) {
      lastAnimatedRef.current = sequenceId;
      return;
    }

    inFlightRef.current = true;
    const runId = ++runRef.current;
    const controller = new AbortController();
    const root = rootRef.current;

    const cleanup = () => {
      if (runRef.current === runId) inFlightRef.current = false;
      controller.abort();
      if (root) cleanupTransitionElement(root);
    };

    void (async () => {
      try {
        if (waitForDestination) {
          try {
            await waitForDestination();
          } catch {
            lastAnimatedRef.current = sequenceId;
            return;
          }
        }
        if (controller.signal.aborted || runRef.current !== runId || !root) return;
        lastAnimatedRef.current = sequenceId;
        const diag = diagnostics ? startTransitionDiagnostics(sequenceId) : null;
        try {
          if (plan.motion === "custom" && plan.customName) {
            const handler = customTransitions?.[plan.customName];
            if (handler) {
              await handler({
                plan,
                root,
                outgoing: null,
                incoming: root,
                signal: controller.signal,
              });
            } else {
              await animateWithWebAnimations(root, { ...plan, motion: "fade" }, controller.signal);
            }
          } else if (!(await runViewTransition(root, plan, controller.signal))) {
            await animateWithWebAnimations(root, plan, controller.signal);
          }
        } finally {
          if (diag) onDiagnostics?.(diag.stop());
        }
      } finally {
        if (runRef.current === runId) inFlightRef.current = false;
      }
    })();

    return cleanup;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    mounted,
    enabled,
    resolved,
    rtl,
    detectedRtl,
    initial,
    hydration,
    browserBack,
    sourceElementPresent,
    reducedMotionProp,
    detectedReducedMotion,
    resolveReducedMotion,
    customTransitions,
    diagnostics,
    onDiagnostics,
    waitForDestination,
  ]);

  if (!mounted || !enabled) {
    return <>{children}</>;
  }
  return (
    <div ref={rootRef} className="aid-navigation-transition-boundary">
      {children}
    </div>
  );
}

export default NavigationTransitionBoundary;
