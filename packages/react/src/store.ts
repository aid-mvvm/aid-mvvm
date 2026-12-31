import {
  ClientCoreException,
  toClientCoreError,
  type ClientCoreError,
  type Result,
} from "./errors.js";
import type {
  ClientCoreDispatchOutcome,
  ClientCoreObserverId,
  ClientCoreSnapshot,
  ClientCoreWasmBinding,
} from "./types.js";

export class ClientCoreStore<
  State,
  Event,
  Snapshot extends ClientCoreSnapshot<State> = ClientCoreSnapshot<State>,
  Effect = unknown,
  Failure = unknown,
  ObserverToken = ClientCoreObserverId,
  CancelEffect = unknown,
  EffectId = unknown,
  ApiResponse = unknown,
> {
  private readonly binding: ClientCoreWasmBinding<
    Snapshot,
    Event,
    ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>,
    ObserverToken,
    CancelEffect,
    EffectId,
    ApiResponse
  >;

  private currentSnapshot: Snapshot;
  private lastError: ClientCoreError<Failure> | undefined;
  private readonly listeners = new Set<() => void>();
  private readonly errorListeners = new Set<() => void>();
  private observerToken: ObserverToken | undefined;
  private closed = false;

  constructor(
    binding: ClientCoreWasmBinding<
      Snapshot,
      Event,
      ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>,
      ObserverToken,
      CancelEffect,
      EffectId,
      ApiResponse
    >,
  ) {
    this.binding = binding;
    this.currentSnapshot = binding.snapshot();
  }

  getSnapshot(): Snapshot {
    return this.currentSnapshot;
  }

  getState(): State {
    return this.currentSnapshot.state;
  }

  getLastError(): ClientCoreError<Failure> | undefined {
    return this.lastError;
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    if (this.listeners.size === 1 && this.observerToken === undefined) {
      this.observerToken = this.binding.addObserver((snapshot) => {
        this.applySnapshot(snapshot);
      });
    }
    let active = true;
    return () => {
      if (!active) {
        return;
      }
      active = false;
      this.listeners.delete(listener);
      if (this.listeners.size === 0 && this.observerToken !== undefined) {
        const token = this.observerToken;
        this.observerToken = undefined;
        this.binding.removeObserver(token);
      }
    };
  }

  subscribeErrors(listener: () => void): () => void {
    this.errorListeners.add(listener);
    let active = true;
    return () => {
      if (!active) {
        return;
      }
      active = false;
      this.errorListeners.delete(listener);
    };
  }

  dispatch(event: Event): Result<
    ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>,
    Failure
  > {
    try {
      const outcome = this.binding.dispatch(event);
      this.applySnapshot(outcome.snapshot);
      this.clearError();
      return { ok: true, value: outcome };
    } catch (error) {
      const clientError = toClientCoreError<Failure>(error);
      this.setLastError(clientError);
      return { ok: false, error: clientError };
    }
  }

  submitEffectResult(
    effect_id: EffectId,
    event: Event,
  ): Result<
    ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>,
    Failure
  > {
    if (typeof this.binding.submitEffectResult !== "function") {
      const clientError = toClientCoreError<Failure>(
        new Error("Binding does not provide submitEffectResult"),
      );
      this.setLastError(clientError);
      return { ok: false, error: clientError };
    }
    try {
      const outcome = this.binding.submitEffectResult(effect_id, event);
      this.applySnapshot(outcome.snapshot);
      this.clearError();
      return { ok: true, value: outcome };
    } catch (error) {
      const clientError = toClientCoreError<Failure>(error);
      this.setLastError(clientError);
      return { ok: false, error: clientError };
    }
  }

  submitApiResponse(
    effect_id: EffectId,
    response: ApiResponse,
  ): Result<
    ClientCoreDispatchOutcome<Snapshot, Effect, Failure, CancelEffect>,
    Failure
  > {
    if (typeof this.binding.submitApiResponse !== "function") {
      const clientError = toClientCoreError<Failure>(
        new Error("Binding does not provide submitApiResponse"),
      );
      this.setLastError(clientError);
      return { ok: false, error: clientError };
    }
    try {
      const outcome = this.binding.submitApiResponse(effect_id, response);
      this.applySnapshot(outcome.snapshot);
      this.clearError();
      return { ok: true, value: outcome };
    } catch (error) {
      const clientError = toClientCoreError<Failure>(error);
      this.setLastError(clientError);
      return { ok: false, error: clientError };
    }
  }

  clearError(): void {
    if (this.lastError !== undefined) {
      this.lastError = undefined;
      this.notifyErrorListeners();
    }
  }

  refresh(): void {
    this.applySnapshot(this.binding.snapshot());
  }

  close(): CancelEffect[] {
    if (this.closed) {
      return [];
    }
    this.closed = true;
    if (this.observerToken !== undefined) {
      const token = this.observerToken;
      this.observerToken = undefined;
      this.binding.removeObserver(token);
    }
    return this.binding.close();
  }

  throwLastError(): void {
    if (this.lastError !== undefined) {
      throw new ClientCoreException(this.lastError);
    }
  }

  private applySnapshot(incoming: Snapshot): void {
    const current = this.currentSnapshot;
    const shouldReplace =
      incoming.revision > current.revision ||
      (incoming.revision === current.revision && incoming !== current);
    if (!shouldReplace) {
      return;
    }
    this.currentSnapshot = incoming;
    for (const listener of [...this.listeners]) {
      listener();
    }
  }

  private setLastError(error: ClientCoreError<Failure>): void {
    this.lastError = error;
    this.notifyErrorListeners();
  }

  private notifyErrorListeners(): void {
    for (const listener of [...this.errorListeners]) {
      listener();
    }
  }
}
