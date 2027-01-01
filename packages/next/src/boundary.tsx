"use client";

import type { ReactNode } from "react";
import type { ClientCoreStore } from "@aid-mvvm/react";
import type { ClientCoreSnapshot } from "@aid-mvvm/react";
import type { AppRouterAdapter } from "./adapter.js";
import {
  useAppRouterNavigation,
  type UseAppRouterNavigationResult,
} from "./sync.js";

export interface AppRouterNavigationBoundaryProps<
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
  getNavigation?: (snapshot: Snapshot) => UseAppRouterNavigationResult<State, Snapshot>["navigation"];
  urlChangeEvent?: (href: string) => Event;
  historyMode?: "push" | "replace";
  children:
    | ReactNode
    | ((result: UseAppRouterNavigationResult<State, Snapshot>) => ReactNode);
}

export function AppRouterNavigationBoundary<
  State,
  Event,
  Snapshot extends ClientCoreSnapshot<State>,
>(props: AppRouterNavigationBoundaryProps<State, Event, Snapshot>) {
  const result = useAppRouterNavigation({
    store: props.store,
    initialSnapshot: props.initialSnapshot,
    adapter: props.adapter,
    getNavigation: props.getNavigation,
    urlChangeEvent: props.urlChangeEvent,
    historyMode: props.historyMode,
  });

  if (typeof props.children === "function") {
    return <>{(props.children as (result: UseAppRouterNavigationResult<State, Snapshot>) => ReactNode)(result)}</>;
  }

  return <>{props.children}</>;
}
