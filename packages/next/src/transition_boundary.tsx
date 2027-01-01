"use client";

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import type {
  ClientCoreSnapshot,
  ClientCoreStore,
  CustomTransitionHandler,
  ResolvedNavigationTransition,
  TransitionDiagnostics,
} from "@aid-mvvm/react";
import {
  animateWithWebAnimations,
  cleanupTransitionElement,
  planNavigationTransition,
  runViewTransition,
  shouldAnimateSequence,
  startTransitionDiagnostics,
} from "@aid-mvvm/react";
import { AppRouterNavigationBoundary, type AppRouterNavigationBoundaryProps } from "./boundary.js";

const useIsomorphicLayoutEffect = typeof window !== "undefined" ? useLayoutEffect : useEffect;

export function defaultGetLastTransition(
  snapshot: any,
): ResolvedNavigationTransition | null | undefined {
  if (!snapshot || typeof snapshot !== "object") return undefined;
  return (
    snapshot.last_transition ??
    snapshot.navigation?.last_transition ??
    snapshot.state?.navigation?.last_transition ??
    snapshot.state?.last_transition ??
    undefined
  );
}

export interface AppRouterTransitionBoundaryProps<
  State,
  Event,
  Snapshot extends ClientCoreSnapshot<State>,
> extends Omit<AppRouterNavigationBoundaryProps<State, Event, Snapshot>, "children"> {
  transitions?: boolean;
  getLastTransition?: (snapshot: Snapshot) => ResolvedNavigationTransition | null | undefined;
  rtl?: boolean;
  reducedMotion?: boolean;
  sourceElementPresent?: boolean;
  customTransitions?: Record<string, CustomTransitionHandler>;
  diagnostics?: boolean;
  onDiagnostics?: (report: TransitionDiagnostics) => void;
  browserBack?: boolean;
  children: ReactNode;
}

interface LocalNavigationTransitionBoundaryProps {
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

// Local equivalent of NavigationTransitionBoundary from
// @aid-mvvm/react. It is implemented here (using only the pure
// transition helpers from @aid-mvvm/react, which do not import
// React) so that this component closes over the same React
// instance as the host app / react-dom. Importing the React
// component itself from @aid-mvvm/react resolves that package's
// own copy of React in monorepo test installs, whose hooks
// dispatcher is null under the host's react-dom, crashing SSR
// with "Cannot read properties of null (reading 'useRef')".
function LocalNavigationTransitionBoundary({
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
}: LocalNavigationTransitionBoundaryProps) {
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
      registeredCustomTransitions: customTransitions ? Object.keys(customTransitions) : undefined,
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

function TransitionWrapper<State, Snapshot extends ClientCoreSnapshot<State>>({
  result,
  getLastTransition,
  rtl,
  reducedMotion,
  sourceElementPresent,
  customTransitions,
  diagnostics,
  onDiagnostics,
  browserBackProp,
  children,
}: {
  result: {
    snapshot: Snapshot;
    href: string;
  };
  getLastTransition: (snapshot: Snapshot) => ResolvedNavigationTransition | null | undefined;
  rtl?: boolean;
  reducedMotion?: boolean;
  sourceElementPresent?: boolean;
  customTransitions?: Record<string, CustomTransitionHandler>;
  diagnostics?: boolean;
  onDiagnostics?: (report: TransitionDiagnostics) => void;
  browserBackProp?: boolean;
  children: ReactNode;
}) {
  const [isInitial, setIsInitial] = useState(true);
  const [popstateBack, setPopstateBack] = useState(false);
  const committedHrefRef = useRef<string>(result.href);
  const waitersRef = useRef<Set<() => void>>(new Set());

  useIsomorphicLayoutEffect(() => {
    committedHrefRef.current = result.href;
    for (const resolve of [...waitersRef.current]) resolve();
    waitersRef.current.clear();
  }, [result.href]);

  useEffect(() => {
    setIsInitial(false);
  }, []);

  useEffect(() => {
    if (typeof window === "undefined") return;
    const onPopState = () => setPopstateBack(true);
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  // Clear the popstate flag after child effects (which plan the
  // transition) have run for this navigation.
  useEffect(() => {
    if (!popstateBack) return;
    const id = setTimeout(() => setPopstateBack(false), 0);
    return () => clearTimeout(id);
  }, [popstateBack, result.href]);

  const waitForDestination = useCallback(() => {
    if (committedHrefRef.current === result.href) return Promise.resolve();
    return new Promise<void>((resolve) => {
      waitersRef.current.add(resolve);
    });
  }, [result.href]);

  const resolved = getLastTransition(result.snapshot);

  return (
    <LocalNavigationTransitionBoundary
      resolved={resolved}
      enabled
      rtl={rtl}
      initial={isInitial}
      hydration={isInitial}
      browserBack={browserBackProp ?? popstateBack}
      reducedMotion={reducedMotion}
      sourceElementPresent={sourceElementPresent}
      customTransitions={customTransitions}
      diagnostics={diagnostics}
      onDiagnostics={onDiagnostics}
      waitForDestination={waitForDestination}
    >
      {children}
    </LocalNavigationTransitionBoundary>
  );
}

export function AppRouterTransitionBoundary<
  State,
  Event,
  Snapshot extends ClientCoreSnapshot<State>,
>(props: AppRouterTransitionBoundaryProps<State, Event, Snapshot>) {
  const {
    transitions = false,
    getLastTransition = defaultGetLastTransition as (
      snapshot: Snapshot,
    ) => ResolvedNavigationTransition | null | undefined,
    rtl,
    reducedMotion,
    sourceElementPresent,
    customTransitions,
    diagnostics,
    onDiagnostics,
    browserBack,
    children,
    ...navigationProps
  } = props;

  if (!transitions) {
    return (
      <AppRouterNavigationBoundary {...navigationProps}>{children}</AppRouterNavigationBoundary>
    );
  }

  return (
    <AppRouterNavigationBoundary {...navigationProps}>
      {(result) => (
        <TransitionWrapper
          result={result}
          getLastTransition={getLastTransition}
          rtl={rtl}
          reducedMotion={reducedMotion}
          sourceElementPresent={sourceElementPresent}
          customTransitions={customTransitions}
          diagnostics={diagnostics}
          onDiagnostics={onDiagnostics}
          browserBackProp={browserBack}
        >
          {children}
        </TransitionWrapper>
      )}
    </AppRouterNavigationBoundary>
  );
}

export default AppRouterTransitionBoundary;
