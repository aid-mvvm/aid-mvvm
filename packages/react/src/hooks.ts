"use client";

import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { toClientCoreError, type ClientCoreError, type Result } from "./errors.js";
import { ClientCoreStore } from "./store.js";
import type {
  ClientCoreDispatchOutcome,
  ClientCoreSnapshot,
  ClientCoreWasmBinding,
} from "./types.js";

export function useClientCoreSnapshot<
  State,
  Snapshot extends ClientCoreSnapshot<State>,
>(
  store: ClientCoreStore<State, unknown, Snapshot, unknown, unknown, unknown, unknown, unknown, unknown> | null | undefined,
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

export function useClientCoreState<
  State,
  Snapshot extends ClientCoreSnapshot<State>,
>(
  store: ClientCoreStore<State, unknown, Snapshot, unknown, unknown, unknown, unknown, unknown, unknown> | null | undefined,
  initialSnapshot: Snapshot,
): State {
  const snapshot = useClientCoreSnapshot(store, initialSnapshot);
  return snapshot.state;
}

export interface UseClientCoreDispatchResult<
  Snapshot,
  Effect,
  Failure,
  CancelEffect,
  Event,
  EffectId,
  ApiResponse,
> {
  dispatch: (
    event: Event,
  ) => Result<ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>, Failure>;
  submitEffectResult: (
    effect_id: EffectId,
    event: Event,
  ) => Result<ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>, Failure>;
  submitApiResponse: (
    effect_id: EffectId,
    response: ApiResponse,
  ) => Result<ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>, Failure>;
}

function unmappedResult<Failure>(
  message: string,
): Result<never, Failure> {
  return {
    ok: false,
    error: { kind: "unmapped", message, cause: undefined },
  };
}

export function useClientCoreDispatch<
  State,
  Event,
  Snapshot extends ClientCoreSnapshot<State>,
  Effect = unknown,
  Failure = unknown,
  ObserverToken = unknown,
  CancelEffect = unknown,
  EffectId = unknown,
  ApiResponse = unknown,
>(
  store: ClientCoreStore<State, Event, Snapshot, Effect, Failure, ObserverToken, CancelEffect, EffectId, ApiResponse> | null | undefined,
  onEffects?: (effects: Effect[]) => void,
): UseClientCoreDispatchResult<Snapshot, Effect, Failure, CancelEffect, Event, EffectId, ApiResponse> {
  const storeRef = useRef(store);
  const onEffectsRef = useRef(onEffects);

  useEffect(() => {
    storeRef.current = store;
    onEffectsRef.current = onEffects;
  }, [store, onEffects]);

  const dispatch = useCallback(
    (event: Event) => {
      const currentStore = storeRef.current;
      if (!currentStore) {
        return unmappedResult<Failure>("ClientCoreStore is not available");
      }
      const result = currentStore.dispatch(event);
      if (result.ok && onEffectsRef.current) {
        onEffectsRef.current(result.value.effects);
      }
      return result;
    },
    [],
  );

  const submitEffectResult = useCallback(
    (effect_id: EffectId, event: Event) => {
      const currentStore = storeRef.current;
      if (!currentStore) {
        return unmappedResult<Failure>("ClientCoreStore is not available");
      }
      const result = currentStore.submitEffectResult(effect_id, event);
      if (result.ok && onEffectsRef.current) {
        onEffectsRef.current(result.value.effects);
      }
      return result;
    },
    [],
  );

  const submitApiResponse = useCallback(
    (effect_id: EffectId, response: ApiResponse) => {
      const currentStore = storeRef.current;
      if (!currentStore) {
        return unmappedResult<Failure>("ClientCoreStore is not available");
      }
      const result = currentStore.submitApiResponse(effect_id, response);
      if (result.ok && onEffectsRef.current) {
        onEffectsRef.current(result.value.effects);
      }
      return result;
    },
    [],
  );

  return { dispatch, submitEffectResult, submitApiResponse };
}

export function useClientCoreEffects<Effect>(
  handler: (effect: Effect) => unknown,
): (effects: Effect[]) => void {
  const handlerRef = useRef(handler);
  const activeRef = useRef(true);

  useEffect(() => {
    handlerRef.current = handler;
  }, [handler]);

  useEffect(() => {
    activeRef.current = true;
    return () => {
      activeRef.current = false;
    };
  }, []);

  return useCallback((effects: Effect[]) => {
    if (!activeRef.current) {
      return;
    }
    for (const effect of effects) {
      try {
        const result = handlerRef.current(effect);
        if (
          result !== null &&
          (typeof result === "object" || typeof result === "function") &&
          typeof (result as { catch?: unknown }).catch === "function"
        ) {
          (result as Promise<unknown>).catch(() => {});
        }
      } catch {
        // Effect handler errors are swallowed so they do not become
        // unhandled exceptions from this callback.
      }
    }
  }, []);
}

export function useClientCoreError<Failure>(
  store: ClientCoreStore<unknown, unknown, ClientCoreSnapshot<unknown>, unknown, Failure, unknown, unknown, unknown, unknown> | null | undefined,
): ClientCoreError<Failure> | undefined {
  const subscribe = useCallback(
    (onStoreChange: () => void) => {
      if (!store) {
        return () => {};
      }
      return store.subscribeErrors(onStoreChange);
    },
    [store],
  );

  const getSnapshot = useCallback(() => {
    return store ? store.getLastError() : undefined;
  }, [store]);

  const getServerSnapshot = useCallback(() => undefined, []);

  return useSyncExternalStore(subscribe, getSnapshot, getServerSnapshot);
}

export interface UseClientCoreStoreOptions {
  deps?: readonly unknown[];
}

export interface UseClientCoreStoreResult<
  State,
  Event,
  Snapshot extends ClientCoreSnapshot<State>,
  Effect,
  Failure,
  ObserverToken,
  CancelEffect,
  EffectId,
  ApiResponse,
> {
  store: ClientCoreStore<State, Event, Snapshot, Effect, Failure, ObserverToken, CancelEffect, EffectId, ApiResponse> | null;
  error: ClientCoreError<Failure> | undefined;
  status: "loading" | "ready" | "error";
}

export function useClientCoreStore<
  State,
  Event,
  Snapshot extends ClientCoreSnapshot<State>,
  Effect = unknown,
  Failure = unknown,
  ObserverToken = unknown,
  CancelEffect = unknown,
  EffectId = unknown,
  ApiResponse = unknown,
>(
  load: () => ClientCoreWasmBinding<Snapshot, Event, ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>, ObserverToken, CancelEffect, EffectId, ApiResponse> | Promise<ClientCoreWasmBinding<Snapshot, Event, ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>, ObserverToken, CancelEffect, EffectId, ApiResponse>>,
  options?: UseClientCoreStoreOptions,
): UseClientCoreStoreResult<State, Event, Snapshot, Effect, Failure, ObserverToken, CancelEffect, EffectId, ApiResponse> {
  const [store, setStore] = useState<ClientCoreStore<State, Event, Snapshot, Effect, Failure, ObserverToken, CancelEffect, EffectId, ApiResponse> | null>(null);
  const [error, setError] = useState<ClientCoreError<Failure> | undefined>(undefined);
  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const storeRef = useRef<ClientCoreStore<State, Event, Snapshot, Effect, Failure, ObserverToken, CancelEffect, EffectId, ApiResponse> | null>(null);
  const loadRef = useRef(load);
  loadRef.current = load;

  const deps = options?.deps ?? [];

  useEffect(() => {
    let cancelled = false;
    setStatus("loading");
    setError(undefined);

    const createStore = (
      binding: ClientCoreWasmBinding<Snapshot, Event, ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>, ObserverToken, CancelEffect, EffectId, ApiResponse>,
    ) => {
      if (cancelled) {
        try {
          binding.close();
        } catch {
          // Ignore errors closing a binding that resolved after unmount.
        }
        return;
      }
      const created = new ClientCoreStore<State, Event, Snapshot, Effect, Failure, ObserverToken, CancelEffect, EffectId, ApiResponse>(binding);
      storeRef.current = created;
      setStore(created);
      setStatus("ready");
    };

    let pending: Promise<ClientCoreWasmBinding<Snapshot, Event, ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>, ObserverToken, CancelEffect, EffectId, ApiResponse>>;
    try {
      pending = Promise.resolve(loadRef.current());
    } catch (loadError) {
      if (!cancelled) {
        setError(toClientCoreError<Failure>(loadError));
        setStatus("error");
      }
      return () => {
        cancelled = true;
      };
    }

    pending.then(createStore).catch((loadError: unknown) => {
      if (!cancelled) {
        setError(toClientCoreError<Failure>(loadError));
        setStatus("error");
      }
    });

    return () => {
      cancelled = true;
      if (storeRef.current) {
        const current = storeRef.current;
        storeRef.current = null;
        current.close();
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);

  return { store, error, status };
}
