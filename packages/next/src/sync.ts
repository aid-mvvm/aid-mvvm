"use client";

import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { ClientCoreError } from "@aid-mvvm/react";
import type { ClientCoreStore } from "@aid-mvvm/react";
import type { ClientCoreSnapshot } from "@aid-mvvm/react";
import type { AppRouterAdapter } from "./adapter.js";
import {
  hrefFromNavigationLocation,
  type NavigationLocation,
} from "./href.js";

export type NavigationHistoryMode = "push" | "replace";

export interface UseAppRouterNavigationOptions<
  State,
  Event,
  Snapshot extends ClientCoreSnapshot<State>,
> {
  store: ClientCoreStore<
    State,
    Event,
    Snapshot,
    unknown,
    unknown,
    unknown,
    unknown,
    unknown,
    unknown
  > | null | undefined;
  initialSnapshot: Snapshot;
  adapter: AppRouterAdapter;
  getNavigation?: (snapshot: Snapshot) => NavigationLocation;
  urlChangeEvent?: (href: string) => Event;
  backEvent?: () => Event;
  hrefForRoute?: (route: unknown) => string | undefined;
  historyMode?: NavigationHistoryMode;
}

export interface UseAppRouterNavigationResult<
  State,
  Snapshot extends ClientCoreSnapshot<State>,
> {
  snapshot: Snapshot;
  navigation: NavigationLocation;
  href: string;
  error: ClientCoreError<unknown> | undefined;
}

function useLocalClientCoreSnapshot<
  State,
  Snapshot extends ClientCoreSnapshot<State>,
>(
  store: ClientCoreStore<
    State,
    unknown,
    Snapshot,
    unknown,
    unknown,
    unknown,
    unknown,
    unknown,
    unknown
  > | null | undefined,
  initialSnapshot: Snapshot,
): Snapshot {
  const subscribe = useCallback(
    (onStoreChange: () => void) => {
      if (!store) {
        return () => {};
      }
      return store.subscribe(onStoreChange);
    },
    [store],
  );

  const getSnapshot = useCallback(() => {
    return store ? store.getSnapshot() : initialSnapshot;
  }, [store, initialSnapshot]);

  const getServerSnapshot = useCallback(() => {
    return initialSnapshot;
  }, [initialSnapshot]);

  return useSyncExternalStore(subscribe, getSnapshot, getServerSnapshot);
}

function defaultGetNavigation(snapshot: {
  state: { navigation: NavigationLocation };
}): NavigationLocation {
  return snapshot.state.navigation;
}

function defaultUrlChangeEvent(href: string): { kind: "open_deep_link"; url: string } {
  return { kind: "open_deep_link", url: href };
}

function defaultBackEvent(): { kind: "navigate"; action: { kind: "back" } } {
  return { kind: "navigate", action: { kind: "back" } };
}

export function useAppRouterNavigation<
  State,
  Event,
  Snapshot extends ClientCoreSnapshot<State>,
>(
  options: UseAppRouterNavigationOptions<State, Event, Snapshot>,
): UseAppRouterNavigationResult<State, Snapshot> {
  const {
    store,
    initialSnapshot,
    adapter,
    getNavigation = defaultGetNavigation as (
      snapshot: Snapshot,
    ) => NavigationLocation,
    urlChangeEvent = defaultUrlChangeEvent as (href: string) => Event,
    backEvent = defaultBackEvent as () => Event,
    hrefForRoute,
    historyMode = "push",
  } = options;

  const snapshot = useLocalClientCoreSnapshot(store, initialSnapshot);
  const navigation = getNavigation(snapshot);
  const href = hrefFromNavigationLocation(navigation);
  const [error, setError] = useState<ClientCoreError<unknown> | undefined>(
    undefined,
  );

  const historyStackRef = useRef<string[]>([]);
  const pendingRequestedHrefRef = useRef<string | undefined>(undefined);
  const lastDispatchedRef = useRef<{ href: string; navigationHref: string } | undefined>(
    undefined,
  );
  const seenStoreRef = useRef<object | null | undefined>(undefined);
  const previousAdapterHrefRef = useRef<string | undefined>(undefined);
  const previousNavigationHrefRef = useRef<string | undefined>(undefined);
  const hrefRef = useRef<string>(href);
  hrefRef.current = href;
  const adapterHref = adapter.href;

  const isBackTarget = useCallback(
    (targetHref: string, currentNavigationHref: string): boolean => {
      if (hrefForRoute) {
        const nav = navigation as unknown as {
          active_stack?: unknown[];
          modals?: { stack?: unknown[] }[];
        };
        const candidates: unknown[] = [];
        if (Array.isArray(nav.active_stack) && nav.active_stack.length >= 2) {
          candidates.push(nav.active_stack[nav.active_stack.length - 2]);
        }
        if (Array.isArray(nav.modals) && nav.modals.length > 0) {
          const topModal = nav.modals[nav.modals.length - 1];
          if (topModal && Array.isArray(topModal.stack)) {
            if (topModal.stack.length >= 2) {
              candidates.push(topModal.stack[topModal.stack.length - 2]);
            }
            // Dismissing the top modal reveals the underlying active route.
            if (Array.isArray(nav.active_stack) && nav.active_stack.length > 0) {
              candidates.push(nav.active_stack[nav.active_stack.length - 1]);
            }
          }
        }
        for (const candidate of candidates) {
          if (hrefForRoute(candidate) === targetHref) {
            return true;
          }
        }
      }
      const stack = historyStackRef.current;
      if (
        stack.length >= 2 &&
        stack[stack.length - 1] === currentNavigationHref &&
        stack[stack.length - 2] === targetHref
      ) {
        return true;
      }
      return false;
    },
    [hrefForRoute, navigation],
  );

  const dispatchUrlChange = useCallback(
    (targetHref: string, currentNavigationHref: string) => {
      if (!store) {
        return;
      }
      if (pendingRequestedHrefRef.current === targetHref) {
        // A pending request only suppresses the URL change that
        // completes it. That completion is the adapter notification
        // for our own push/replace/back, which arrives when the
        // navigation href already matches the requested href.
        // Clear it here (the synchronization effect may not run
        // again for this change) so a later browser navigation to
        // the same href is not mistaken for the completed request.
        pendingRequestedHrefRef.current = undefined;
        if (targetHref === currentNavigationHref) {
          return;
        }
        // Navigation has since moved away from the requested href,
        // so this is a new browser navigation (e.g. forward) to a
        // previously requested href; fall through and dispatch.
      }
      if (targetHref === currentNavigationHref) {
        return;
      }
      if (
        lastDispatchedRef.current &&
        lastDispatchedRef.current.href === targetHref &&
        lastDispatchedRef.current.navigationHref === currentNavigationHref
      ) {
        return;
      }
      lastDispatchedRef.current = {
        href: targetHref,
        navigationHref: currentNavigationHref,
      };
      const wasBack = isBackTarget(targetHref, currentNavigationHref);
      const event = wasBack ? backEvent() : urlChangeEvent(targetHref);
      const result = store.dispatch(event);
      if (!result.ok) {
        setError(result.error as ClientCoreError<unknown>);
        pendingRequestedHrefRef.current = currentNavigationHref;
        if (adapter.href !== currentNavigationHref) {
          adapter.replace(currentNavigationHref);
        }
      } else {
        setError(undefined);
        // Keep the history stack mirroring browser history so that
        // a subsequent forward navigation is not mistaken for a
        // back navigation (and vice versa). This must happen here,
        // synchronously with the dispatch, because the subscription
        // path dispatches before the synchronization effect runs.
        const stack = historyStackRef.current;
        if (wasBack) {
          if (
            stack.length >= 2 &&
            stack[stack.length - 1] === currentNavigationHref &&
            stack[stack.length - 2] === targetHref
          ) {
            stack.pop();
          } else if (stack.length > 0 && stack[stack.length - 1] === currentNavigationHref) {
            stack.pop();
          }
        } else if (stack.length === 0 || stack[stack.length - 1] !== targetHref) {
          stack.push(targetHref);
        }
      }
    },
    [adapter, backEvent, isBackTarget, store, urlChangeEvent],
  );

  // Subscribe to adapter notifications (fake adapters in tests, and any
  // adapter that can push URL changes without a re-render). Use the
  // latest navigation href via a ref so a synchronous notification
  // triggered by our own push/replace/back does not dispatch.
  useEffect(() => {
    if (typeof adapter.subscribe !== "function") {
      return;
    }
    return adapter.subscribe(() => {
      dispatchUrlChange(adapter.href, hrefRef.current);
    });
  }, [adapter, dispatchUrlChange]);

  // Single synchronization effect: decide, from what changed since
  // the previous render, whether the URL or the navigation state
  // moved first.
  useEffect(() => {
    if (!store) {
      seenStoreRef.current = undefined;
      previousAdapterHrefRef.current = undefined;
      previousNavigationHrefRef.current = undefined;
      return;
    }

    if (seenStoreRef.current !== store) {
      seenStoreRef.current = store;
      previousAdapterHrefRef.current = adapterHref;
      previousNavigationHrefRef.current = href;
      if (adapterHref !== href) {
        // First appearance after hydration: treat the current URL
        // as a deep link once. If it matches, do nothing.
        dispatchUrlChange(adapterHref, href);
      } else if (historyStackRef.current.length === 0) {
        historyStackRef.current = [href];
      }
      return;
    }

    const previousAdapterHref = previousAdapterHrefRef.current;
    const previousNavigationHref = previousNavigationHrefRef.current;
    const adapterChanged =
      previousAdapterHref !== undefined && adapterHref !== previousAdapterHref;
    const navigationChanged =
      previousNavigationHref !== undefined && href !== previousNavigationHref;

    if (adapterHref === href) {
      if (pendingRequestedHrefRef.current === adapterHref) {
        pendingRequestedHrefRef.current = undefined;
      }
      const stack = historyStackRef.current;
      if (stack.length >= 2 && stack[stack.length - 2] === href && stack[stack.length - 1] !== href) {
        // Returning to the previous entry (e.g. browser back whose
        // dispatch did not update the stack): pop instead of pushing
        // a duplicate, so forward detection stays correct.
        stack.pop();
      } else if (stack.length === 0 || stack[stack.length - 1] !== href) {
        stack.push(href);
      }
      previousAdapterHrefRef.current = adapterHref;
      previousNavigationHrefRef.current = href;
      return;
    }

    if (pendingRequestedHrefRef.current === adapterHref && adapterHref === href) {
      // The adapter moved to a href we requested; do not dispatch.
      pendingRequestedHrefRef.current = undefined;
      previousAdapterHrefRef.current = adapterHref;
      previousNavigationHrefRef.current = href;
      return;
    }
    if (pendingRequestedHrefRef.current === adapterHref) {
      // Stale pending request: navigation has moved away from the
      // requested href, so this adapter change is a new browser
      // navigation (e.g. forward) and must be dispatched below.
      pendingRequestedHrefRef.current = undefined;
    }

    if (navigationChanged && !adapterChanged) {
      // Navigation state moved ahead of the URL. Reflect it in the
      // URL; do not dispatch a URL event for the stale adapter href.
      const stack = historyStackRef.current;
      const canGoBack =
        previousNavigationHref !== undefined &&
        stack.length >= 2 &&
        stack[stack.length - 1] === previousNavigationHref &&
        stack[stack.length - 2] === href;
      pendingRequestedHrefRef.current = href;
      if (canGoBack) {
        stack.pop();
        adapter.back();
      } else if (historyMode === "replace") {
        if (stack.length > 0) {
          stack[stack.length - 1] = href;
        } else {
          stack.push(href);
        }
        adapter.replace(href);
      } else {
        stack.push(href);
        adapter.push(href);
      }
      previousAdapterHrefRef.current = adapterHref;
      previousNavigationHrefRef.current = href;
      return;
    }

    if (adapterChanged) {
      // The URL moved (browser back/forward, deep link, or an
      // external navigation) and differs from navigation state.
      dispatchUrlChange(adapterHref, href);
      previousAdapterHrefRef.current = adapterHref;
      previousNavigationHrefRef.current = href;
      return;
    }

    // Neither changed but they still differ (e.g. a previous
    // dispatch was suppressed). Dispatch once; lastDispatchedRef
    // prevents looping.
    dispatchUrlChange(adapterHref, href);
    previousAdapterHrefRef.current = adapterHref;
    previousNavigationHrefRef.current = href;
  }, [adapter, adapterHref, dispatchUrlChange, href, historyMode, store]);

  return { snapshot, navigation, href, error };
}
