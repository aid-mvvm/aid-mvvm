export interface ClientCoreSnapshot<State> {
  revision: number;
  state: State;
  closed: boolean;
}

export interface ClientCoreObserverId {
  value: number | string;
}

export interface ClientCoreDispatchOutcome<
  Snapshot,
  Effect,
  Failure,
  CancelEffect = unknown,
> {
  snapshot: Snapshot;
  effects: Effect[];
  cancelled_effects: CancelEffect[];
  ignored: boolean;
  queued: boolean;
  later_errors: Failure[];
}

export interface ClientCoreWasmBinding<
  Snapshot extends ClientCoreSnapshot<unknown>,
  Event,
  Outcome,
  ObserverToken = ClientCoreObserverId,
  CancelEffect = unknown,
  EffectId = unknown,
  ApiResponse = unknown,
> {
  snapshot(): Snapshot;
  dispatch(event: Event): Outcome;
  addObserver(callback: (snapshot: Snapshot) => void): ObserverToken;
  removeObserver(token: ObserverToken): boolean;
  close(): CancelEffect[];
  submitEffectResult?(effect_id: EffectId, event: Event): Outcome;
  submitApiResponse?(effect_id: EffectId, response: ApiResponse): Outcome;
}
