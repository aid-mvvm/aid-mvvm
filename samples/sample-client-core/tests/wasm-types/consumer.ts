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
  type EffectMetadata,
  type EffectPriorityChange,
  type ScreenId,
  type SerializedReconstructedStack,
  ItemsApp,
  type ItemsSnapshot,
  type ItemsDispatchOutcome,
  type ItemsError,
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

export type ItemsActiveEffectIdsReturnsEffectIdArray = Expect<
  Equal<ReturnType<ItemsApp["activeEffectIds"]>, EffectId[]>
>;
export type ItemsCloseReturnsCancelEffectArray = Expect<
  Equal<ReturnType<ItemsApp["close"]>, CancelEffect[]>
>;
export type ItemsAddObserverParameterIsSnapshotCallback = Expect<
  Equal<Parameters<ItemsApp["addObserver"]>[0], (snapshot: ItemsSnapshot) => void>
>;
export type ItemsQueuedIsBoolean = Expect<Equal<ItemsDispatchOutcome["queued"], boolean>>;

export type AppDispatchOutcomeHasEffectSchedules = Expect<
  AppDispatchOutcome extends { effect_schedules: readonly EffectMetadata[] | undefined }
    ? true
    : false
>;
export type AppDispatchOutcomeHasPriorityChanges = Expect<
  AppDispatchOutcome extends { priority_changes: readonly EffectPriorityChange[] | undefined }
    ? true
    : false
>;
export type ItemsDispatchOutcomeHasEffectSchedules = Expect<
  ItemsDispatchOutcome extends { effect_schedules: readonly EffectMetadata[] | undefined }
    ? true
    : false
>;
export type ItemsDispatchOutcomeHasPriorityChanges = Expect<
  ItemsDispatchOutcome extends { priority_changes: readonly EffectPriorityChange[] | undefined }
    ? true
    : false
>;
export type SerializedReconstructedStackHasScreenIds = Expect<
  SerializedReconstructedStack extends { entries: readonly { screen_id: ScreenId }[] }
    ? true
    : false
>;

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

export function exerciseItemsApp(): void {
  const config: SampleConfig = {
    api_base_url: "https://example.test",
    environment: "test",
    max_items: 10,
  };
  const app = new ItemsApp(config);

  const outcome = app.dispatch({ kind: "load_list" });
  const queued: boolean = outcome.queued;
  const laterErrors: ItemsError[] = outcome.later_errors;

  const observerId: ObserverId = app.addObserver((snapshot: ItemsSnapshot) => {
    void snapshot;
  });

  const activeEffectIds: EffectId[] = app.activeEffectIds();
  const backOutcome = app.dispatch({ kind: "back" });
  const cancelEffects: CancelEffect[] = app.close();

  void queued;
  void laterErrors;
  void observerId;
  void activeEffectIds;
  void backOutcome;
  void cancelEffects;

  // @ts-expect-error queued is a boolean, not a string
  const queuedAsString: string = outcome.queued;
  void queuedAsString;
}
