// This file type-checks the generated WASM declarations from a consumer's perspective.
import {
  SampleApp,
  type SampleError,
  type SampleConfig,
  type EffectId,
  type CancelEffect,
  type AppSnapshot,
  type ObserverId,
  type AppDispatchOutcome,
} from "./sample_client_core.js";

type Equal<A, B> = (<T>() => T extends A ? 1 : 2) extends (<T>() => T extends B ? 1 : 2) ? true : false;
type Expect<T extends true> = T;

export type ActiveEffectIdsReturnsEffectIdArray = Expect<
  Equal<ReturnType<SampleApp["activeEffectIds"]>, EffectId[]>
>;
export type CloseReturnsCancelEffectArray = Expect<
  Equal<ReturnType<SampleApp["close"]>, CancelEffect[]>
>;
export type AddObserverParameterIsSnapshotCallback = Expect<
  Equal<Parameters<SampleApp["addObserver"]>[0], (snapshot: AppSnapshot) => void>
>;
export type QueuedIsBoolean = Expect<Equal<AppDispatchOutcome["queued"], boolean>>;

export function exerciseSampleApp(): void {
  const config: SampleConfig = {
    api_base_url: "https://example.test",
    environment: "test",
    max_items: 10,
  };
  const app = new SampleApp(config);

  const activeEffectIds: EffectId[] = app.activeEffectIds();
  const cancelEffects: CancelEffect[] = app.close();

  const observerId: ObserverId = app.addObserver((snapshot: AppSnapshot) => {
    void snapshot;
  });

  const outcome = app.dispatch({ kind: "load_items" });
  const queued: boolean = outcome.queued;
  const laterErrors: SampleError[] = outcome.later_errors;

  void activeEffectIds;
  void cancelEffects;
  void observerId;
  void queued;
  void laterErrors;

  // @ts-expect-error queued is a boolean, not a string
  const queuedAsString: string = outcome.queued;
  void queuedAsString;
}
