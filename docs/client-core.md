# Client-core standard

## Purpose and scope

This standard describes how an app creates its own
`<prefix>-client-core` repository. A client-core repository is a shared
Rust crate that holds the app's configuration, view models, client
rules, routes, and coordinators, and generates that app's own bindings.

It works for private application repositories that depend on the
public framework crates `aid-mvvm-core` and `aid-mvvm-router`. The
framework provides only library crates. Each app ships one Rust
binary from its own `<prefix>-client-core`. Platform libraries wrap
the app-generated bindings and do not bundle a separate framework
binary.

The reference implementation is `samples/sample-client-core`. It is a
standalone crate outside the framework workspace, and it depends on
the framework crates by path.

Related documents:

- [sample README](../samples/sample-client-core/README.md)
- [conformance fixtures](conformance-fixtures.md)
- [bindings spike report](bindings-spike-report.md)
- [bindings decision report](bindings-decision-report.md)
- [releasing](releasing.md)
- [README](../README.md)

Conventions used in this document: MUST/SHOULD language is not used;
rules are stated directly. Where the standard prescribes something
the sample does not do yet, the text says "The sample does not do
this yet."

## Repository layout

A `<prefix>-client-core` repository is organized as follows.

- App configuration: `src/config.rs`, a validated config record.
  The sample has `SampleConfig` with `api_base_url`, `environment`,
  and `max_items`. Its `validate()` rejects an empty or non-http(s)
  `api_base_url`, an empty `environment`, and `max_items` of zero
  with `SampleError::InvalidConfig`.
- View models and client rules: per-feature reducers under
  `src/features/<feature>/` (see the per-feature layout section).
- Routes: the app-level route enum in `src/navigation.rs`, which
  composes the feature route enums, and the navigation projection.
  The sample keeps these in `src/navigation.rs`; `SampleRoute`
  implements the router `Route` trait, and navigation state is kept
  inside `SampleState.navigation`.
- Coordinators: `src/coordinators.rs` holds the app-level
  coordinator handler, which implements the router trait
  `CoordinatorHandler<R>` for the app route enum and dispatches by
  coordinator ID to the feature coordinators. Each feature that owns
  navigation has `src/features/<feature>/coordinator.rs`. The sample
  does not use coordinators or guards yet; see
  [Coordinators, guards, and deep links](#coordinators-guards-and-deep-links).
- Engine: a target-independent type wrapping the core `Store`. The
  sample has `src/engine.rs` with `SampleClientCore`.
- Binding entry points: `src/bindings/`, with a native UniFFI facade
  and a WASM facade. The sample has
  `src/bindings/uniffi_facade.rs` and
  `src/bindings/wasm_facade.rs`, selected by `target_arch` in
  `src/bindings/mod.rs`. Both expose `SampleApp`.
- Binding generator: `src/bin/generate_bindings.rs` and
  `scripts/generate-bindings.sh`.
- WASM build: `scripts/build-wasm-bindings.sh`.
- Generator manifest: `generation.toml`, consumed by the
  `aid-mvvm-generate` binary in `crates/aid-mvvm-generate`. The
  sample has `samples/sample-client-core/generation.toml` and
  `samples/sample-client-core/openapi/catalog.json`; generated
  output is committed under `samples/*/generated/aid/**`.
- Tests: Rust tests in separate files under `tests/`, Node tests for
  WASM bindings, and JSON fixtures under `fixtures/`.
- Verification: one `scripts/verify.sh` at the repository root.
- Crate settings: `crate-type = ["cdylib", "rlib"]`, its own
  `[workspace]` table when it lives beside other crates,
  `unsafe_code = "forbid"`, and Clippy denying `unwrap_used`,
  `expect_used`, and `panic`, as the sample does.

The sample's actual layout is:

- `src/config.rs`
- `src/types.rs`
- `src/navigation.rs`
- `src/reducer.rs`
- `src/engine.rs`
- `src/bindings/uniffi_facade.rs`
- `src/bindings/wasm_facade.rs`
- `src/bin/generate_bindings.rs`
- `scripts/generate-bindings.sh`
- `scripts/build-wasm-bindings.sh`
- `scripts/check-conformance.sh`
- `scripts/check-wasm-types.sh`
- `generation.toml`
- `openapi/catalog.json`
- `generated/aid/`
- `tests/`
- `fixtures/conformance/`

The sample is organized by layer (`config.rs`, `types.rs`,
`navigation.rs`, `reducer.rs`, `engine.rs`) rather than by feature.
The sample does not use the per-feature layout yet.

## Configuration and secrets

Client configuration contains no secrets: no tokens, passwords, API
keys, or signing keys. Credentials stay in platform secure storage,
for example the platform keychain or keystore. When an effect needs
a credential, the platform attaches it while executing the effect,
for example by adding an authorization header when it transports an
API request. Rust builds the request without the credential.

Config is validated before the app is created. The sample's
`SampleClientCore::new` calls `config.validate()` first. The sample
config has no secret fields, which matches this rule.

## Per-feature layout and naming

Every client-core crate uses one standard per-feature layout, so a
change to one feature does not require reading other features. For
a feature named `item_list`:

```text
src/features/item_list/
  mod.rs          short scope comment, public exports, and submodule declarations
  state.rs        ItemListState
  event.rs        ItemListEvent
  effect.rs       ItemListEffect
  reducer.rs      update(state, event)
  routes.rs       ItemListRoute
  coordinator.rs  ItemListCoordinator, feature guards, and deep-link mapping
  tests/
    reducer.rs
    sequences.rs
tests/item_list_conformance.rs    public integration tests
fixtures/item_list/               JSON fixtures
```

Each feature defines `ItemListRoute` in `routes.rs`. `coordinator.rs`
defines the feature's coordinator, its `NavigationGuard`
implementations, and the conversion between `ItemListRoute` and the
router `SerializedRoute` (path and parameters) used for deep links. A
feature that owns no navigation may omit `coordinator.rs`.

Matching native names for the same feature are SwiftUI
`ItemListView.swift`, Jetpack Compose `ItemListScreen.kt`, and React
`item-list-view.tsx`. Native and web views only render state
snapshots and send events. Any code generator, when added, produces
this same layout.

The sample does not use this layout yet. It keeps all types in
`src/types.rs`, one reducer in `src/reducer.rs`, routes in
`src/navigation.rs`, and tests in `tests/client_core_behavior.rs`,
`tests/uniffi_facade_behavior.rs`,
`tests/uniffi_binding_generation.rs`, `tests/wasm/`, and
`tests/conformance/`, with fixtures in `fixtures/conformance/`.

## Typed contracts

Each feature uses distinct ID types (newtypes) instead of bare
strings where identity matters. Each feature has feature-local
event and effect enums and typed errors. Reducers use exhaustive
`match` statements without wildcard (`_`) arms, so adding a variant
is a compile error until every feature handles it.

FFI types stay limited to records, enums, strings, and lists. Avoid
custom procedural macros and deeply nested generics. Aim for
roughly 150 to 300 lines per new reducer or contract file. Split
large screens into child features. Keep the general limit of
splitting files before about 1,000 lines.

The sample differs: it uses `String` for
`CatalogItem.id`, `selected_item_id`, and
`SampleRoute::ItemDetail { item_id }` instead of distinct ID types,
and its types are app-wide rather than feature-local. Its matches
are exhaustive without wildcard arms, and its files are well under
these limits.

## Registering view models and route enums

- An app defines its own concrete state, event, effect, route, and
  error types in its client-core crate and instantiates the generic
  core `Store<R>` with its own reducer, which implements the core
  `Reducer` trait (`type State`, `type Event`, `type Effect:
  HasEffectId`, `type Error`, and `fn reduce(&self, state, event) ->
  Result<Transition<State, Effect>, Error>`).
- The sample has one reducer, `SampleReducer`, and
  `SampleClientCore::new` builds `Store::new(reducer.clone(),
  initial)`.
- Route enums: the app's route enum implements the router `Route`
  trait (`to_serialized` and `from_serialized`). The sample's
  `SampleRoute` does this in `src/navigation.rs`, mapping routes
  to paths such as `/home`, `/items/detail` with an `id` parameter,
  `/settings`, and `/help`. Deep links are parsed with
  `aid_mvvm_router::parse_deep_link::<SampleRoute>`.
- With several features, each feature owns its reducer and route
  enum, and the app composes them into one app-level state, event
  enum, and route enum that the facade exports. The sample does
  not do this yet, because it has a single app-wide reducer and
  route enum.
- A central route and event registry is generated by
  `aid-mvvm-generate` from the typed enum sources listed in
  `generation.toml`. It is written to `generated/aid/registry.rs`
  under `samples/*/generated/aid/**`, includes stable snake_case
  route and event names, and includes a `Back` event
  (`BACK_EVENT`) for back navigation even when no source enum
  declares one.
- How an app registers coordinators, guards, and deep links is
  described in
  [Coordinators, guards, and deep links](#coordinators-guards-and-deep-links).

## Effect contract

- Reducers are pure and synchronous. `reduce` takes the current
  state and one event and returns a `Transition` with the next
  state and a list of effects, or a typed error. The core does no
  I/O itself: it does not open network connections, read files, or
  start timers. Pass time and other external inputs as event data.
- Platforms execute the effects the outcome returns and send result
  events back.
- Every effect carries an `EffectId` (`HasEffectId`). The store
  registers emitted effect IDs. A result whose effect ID is no
  longer active is ignored: the outcome has `ignored: true` and
  the state is unchanged. Results after the screen is closed are
  ignored too.
- When a screen closes, `Store::close_screen` marks the snapshot
  closed, clears queued events, deactivates outstanding effects,
  and returns them as `cancelled_effects` so the platform can
  cancel the matching work. The sample exposes this as `close()`.
- API calls: Rust builds the request. `ApiRequest` holds
  `effect_id`, `method` (`ApiMethod`: Get, Post, Put, Patch,
  Delete), `path`, ordered headers, and an optional byte body.
  The platform only transports the bytes and returns an
  `ApiResponse` with the effect ID. Rust parses the response into
  an event through the `ResponseParser` trait. The sample's
  `SampleReducer` implements `ResponseParser<SampleEvent>` and
  turns a successful JSON body into `SampleEvent::ItemsLoaded`.
- The sample's `submit_api_response(effect_id, response)` also
  requires the `effect_id` argument to equal `response.effect_id`;
  a mismatch returns an ignored outcome.
- Outcome fields the platform reads: `snapshot`, `effects`,
  `cancelled_effects`, `ignored`, `queued`, `later_errors`,
  `effect_schedules`, and `priority_changes`. `effect_schedules`
  and `priority_changes` are also present on the sample
  `AppDispatchOutcome` and `ItemsDispatchOutcome`. `queued` is
  true when the core store queued this call because another
  dispatch was in progress, including a same-thread re-entrant
  dispatch from an observer and a cross-thread dispatch. The
  queued caller receives empty `effects` and the snapshot from
  the moment it was queued, and the first caller receives the
  combined effects and final snapshot. `queued` is false when
  the call ran immediately or the outcome was ignored.
- Effect scheduling metadata: an effect may carry an owning
  screen ID, a priority (`EffectPriority::High`,
  `EffectPriority::Normal`, or `EffectPriority::Background`),
  and optional prerequisite effect IDs, expressed through
  `EffectSchedule` and reported as `EffectMetadata` in
  `effect_schedules`. Existing effects default to normal
  priority. The dispatch outcome orders effects by priority
  and preserves emission order for ties.
- Platforms must not start an effect whose prerequisites are
  still outstanding; they can use `EffectTracker::is_ready` or
  check `prerequisite_effect_ids` against the active effects.
  Deep-link scheduling is described under
  [Hierarchical deep links and effect scheduling](#hierarchical-deep-links-and-effect-scheduling).
- Cancellation and priority changes: reducers cancel individual
  effects and change the priority of outstanding effects
  through `Transition::with_cancelled_effects` and
  `Transition::with_priority_changes`. The store deactivates
  cancelled effects and rechecks cancellation before applying
  queued results. Late, duplicate, and cancelled results are
  ignored. This covers closing the store, closing a document
  tab, and combined outcomes from queued re-entrant dispatches.
- Platform capabilities: platforms report which capabilities
  they support by sending that information as event data (for
  example in the event that starts a screen), so a shared reducer
  can enable an action only where the platform supports it. There
  is no dedicated capability type in the framework, and the sample
  does not report capabilities yet.
- The sample's effects are `SampleEffect::FetchItems { effect_id,
  request }` and `SampleEffect::TrackSelection { effect_id,
  item_id }`.

## Navigation as state

- Navigation is state. The router's `NavigationState` holds the
  active stack, tabs, and modals. The sample projects it into the
  concrete `AppNavigationState` record (`active_tab`,
  `active_stack`, `modals`, `current_route`, `serialized_current`)
  stored in `SampleState.navigation`, so every snapshot carries the
  current navigation state.
- Platforms render the router's current navigation state from the
  snapshot. They do not apply push, pop, present, or dismiss
  commands themselves.
- User navigation, including swipe-back on iOS, the system back
  button on Android, and browser back on the web, is sent as an
  event into the router. The sample sends
  `SampleEvent::Navigate { action }` with an `AppNavigationAction`
  (Push, Pop, Back, PopToRoot, PresentModal, DismissModal,
  Reset), which the reducer converts to a router `NavigationEvent`
  and applies with `reduce_navigation`. The router's
  `NavigationEvent` also has PopToDepth, Replace,
  DismissAllModals, and SwitchTab, which the sample's action enum
  does not expose.
- `NavigationEvent::Back` pops inside the top modal's stack if it
  is deeper than its root, otherwise dismisses the top modal, and
  if no modal is open pops the active stack.
- Deep links arrive as `SampleEvent::OpenDeepLink { url }` and are
  pushed as a route. Hierarchical deep links that reconstruct a
  full stack are described under
  [Hierarchical deep links and effect scheduling](#hierarchical-deep-links-and-effect-scheduling);
  the existing push behavior remains available.

## Dynamic document tabs

- The router's existing `TabId` and `NavigationEvent::SwitchTab` model a
  fixed set of app sections. Dynamic document tabs are a separate model
  in `aid-mvvm-router`, in the `tabs` module.
- `TabWorkspace<R>` is an ordered list of `DocumentTab<R>` values. Each
  tab has a stable `TabId`, a title, a pinned flag, its own
  `NavigationState<R>` (stack and modals), and outstanding effect IDs.
- `TabWorkspace::empty()` starts with no tabs.
  `TabWorkspace::with_pinned_home(tab_id, title, root)` creates an
  optional pinned home tab that stays first and cannot be closed or
  reordered.
- Events: `Open` with `TabPlacement::End` or `TabPlacement::AfterActive`,
  `Select`, `Close`, `CloseOthers`, `Reorder`, `SelectNext`,
  `SelectPrevious`, `Navigate`, `OpenDeepLink`, `TrackEffect`,
  `CompleteEffect`, and `Restore`.
- A newly opened tab becomes active. Closing the active tab activates
  the tab that moves into its index, otherwise the previous tab,
  otherwise no tab. Closing a tab emits `TabWorkspaceEffect::Cancel`
  for each outstanding effect tracked on that tab. `CloseOthers` keeps
  the chosen tab and the pinned home tab.
- `SelectNext` and `SelectPrevious` wrap around.
- `Navigate` applies a `NavigationEvent` only to the active tab,
  including `Back`.
- `OpenDeepLink` uses `DeepLinkTabPolicy::FocusExisting` to focus an
  existing tab whose active route matches, preferring the active tab,
  or `DeepLinkTabPolicy::OpenNew` to always open a new tab.
- `OpenDeepLinkStack` opens a tab containing the full reconstructed
  stack for a hierarchical deep link. With
  `DeepLinkTabPolicy::FocusExisting`, an existing tab with the
  given tab ID is focused and preserves its existing stack and
  state; otherwise a new tab is opened. Save and restore preserve
  the reconstructed stack.
- `TabWorkspace::to_json` and `TabWorkspace::from_json` serialize and
  restore the workspace. `from_json` validates the restored workspace.
  `Restore` replaces the workspace with a validated workspace.
- Because UniFFI and tsify cannot export generic types, bindings use
  concrete `Serialized*` mirrors for `SerializedRoute`:
  `SerializedTabWorkspace`, `SerializedTabWorkspaceEvent`,
  `SerializedDocumentTab`, `SerializedNavigationState`, and
  `SerializedTabWorkspaceTransition`.
- Native UniFFI exports `reduce_serialized_tab_workspace`. WASM
  exports `reduce_serialized_tab_workspace_json`, which takes and
  returns JSON strings.
- Golden coverage lives in
  `crates/aid-mvvm-router/fixtures/golden/tab_workspace_sequence.json`
  and is replayed by
  `crates/aid-mvvm-router/tests/tab_workspace_golden.rs`.
  `scripts/update-goldens.sh router` regenerates it.
- The sample items feature uses this workspace: the initial snapshot
  has a pinned home tab with id `"home"` and title `"Items"`, showing
  the items list. Opening an item detail, with `OpenItem` or a deep
  link `/items/detail?id=...`, opens or focuses that item's document
  tab, with the stable tab id `item:{item_id}`; an existing tab is
  focused instead of duplicated. `ItemsState.tabs` is part of the
  items snapshot over UniFFI and WASM, while `ItemsState.navigation`
  remains the active tab's navigation projection, and each document
  tab stores its own navigation and detail status. The events
  `SelectTab`, `CloseTab`, `CloseOtherTabs`, `ReorderTab`,
  `SelectNextTab`, and `SelectPreviousTab` operate the workspace.
  Navigation and Back apply only to the active tab; Back on a detail
  tab whose stack is only the detail root fails because that root
  cannot be popped, so the home tab is selected to return to the
  list. Golden coverage includes
  `fixtures/items/document_tabs_sequence.json`. Consumers pinned to
  an older commit keep the old snapshot; when they update, they must
  read `state.tabs`, and they must not expect Back on a detail tab to
  return to the list.

## Coordinators, guards, and deep links

The router crate `aid-mvvm-router` provides `CoordinatorTree<R>`. It
stores the navigation state and a tree of coordinators identified by
`CoordinatorId`. It is generic over one route type `R`, so an app
uses its app-level route enum, here called `AppRoute`, with one
variant per feature route enum, for example an
`ItemList(ItemListRoute)` variant. `AppRoute` implements `Route` by
delegating to each feature's deep-link mapping.

A coordinator is a type implementing `CoordinatorHandler<R>`. Its
required method is `handle_route(&mut self, coordinator_id, route,
state)`, which returns a `CoordinatorAction<R>`: `Navigate(Vec<
NavigationEvent<R>>)`, `NoOp`, `StartChild { child_id, events }`,
`Finish { reason, events }`, or `ForwardToParent`.
`ItemListCoordinator` implements `CoordinatorHandler<AppRoute>`, handles
the routes that belong to `item_list`, and returns `ForwardToParent`
for the rest. Forwarding from the root returns
`CoordinatorError::UnhandledRoute`. The optional hooks
`on_child_started` and `on_child_finished` return follow-up navigation
events.

Registration:

1. Create the tree with `CoordinatorTree::new(root_id,
   initial_navigation)`, where `root_id` comes from
   `CoordinatorId::new(...)` and must not be empty.
2. Write the app-level handler in `src/coordinators.rs`. It holds the
   feature coordinators and implements `CoordinatorHandler<AppRoute>`
   by matching `coordinator_id` and delegating to the matching feature
   coordinator. The tree does not store handlers; the caller passes
   the handler to each call.
3. Start a feature coordinator as a child with
   `tree.start_child(parent_id, child_id, initial_events, handler)`,
   or return `CoordinatorAction::StartChild` from a handler.
   Coordinator IDs must be unique within the tree
   (`CoordinatorError::DuplicateCoordinatorId`). Use stable IDs such
   as `item_list`. A feature that starts another flow starts it as
   its own child.

Guards: a feature guard implements `NavigationGuard<AppRoute>`, whose
`evaluate` method returns `NavigationGuardDecision::Allow`,
`Deny { reason }`, or `Redirect { destination }`. Guards are not stored
in the tree either. Pass them as a slice `&[&dyn NavigationGuard<R>]`
to `tree.route_guarded(...)`; use `tree.route(...)` for unguarded
routing. A denial returns `GuardError::Denied`; a redirect loop or
exceeding `DEFAULT_MAX_GUARD_REDIRECTS` (8) returns
`GuardError::RedirectLoop`. The app-level `src/coordinators.rs`
assembles the guard list from the app-wide guards and the feature
guards in a fixed order.

Deep links: `tree.route_deep_link(coordinator_id, link, handler,
guards)` parses the link with `parse_deep_link::<R>`, which calls
`R::from_serialized`, then runs the guards and routes the result. The
app sends deep links as events. The parser accepts any valid scheme
and host, so an app that restricts schemes or hosts checks them
before routing. `tree.route_deep_link_stack` reconstructs a
hierarchical stack instead; see
[Hierarchical deep links and effect scheduling](#hierarchical-deep-links-and-effect-scheduling).

## Hierarchical deep links and effect scheduling

Hierarchical deep links reconstruct the stack from the root to the
destination instead of only pushing the destination route. The
existing push behavior through `route_deep_link` and
`SampleEvent::OpenDeepLink` remains available.

Defining hierarchical routes: opt in by implementing
`Route::parent_route`. Its default returns `None`, so existing
routes keep their current behavior. `resolve_deep_link_stack` and
`resolve_route_stack` parse with the existing parser and build the
ordered stack from root to destination. Cycles return
`DeepLinkError::CycleDetected` and an unbounded hierarchy returns
`DeepLinkError::HierarchyTooDeep`. The default maximum depth is
`DEFAULT_MAX_DEEP_LINK_STACK_DEPTH` (32).

Applying a reconstructed stack: `NavigationEvent::ReplaceStack {
routes }` atomically replaces the active stack and clears open
modals. Every reconstructed route passes through guards via
`evaluate_stack_guards`. A denial leaves state unchanged. A
redirect resolves to a new valid stack within the existing
redirect limit.

Coordinator entry point: `CoordinatorTree::route_deep_link_stack`
reconstructs and applies the stack. Existing
`route_deep_link` remains available.

Document tabs: `TabWorkspaceEvent::OpenDeepLinkStack` opens a new
tab containing the full reconstructed stack. `FocusExisting`
preserves that tab's existing stack and state. Save and restore
preserve the reconstructed stack.

Transitions: reconstructing a stack from a deep link and restoring
one resolve to transition `none`. Navigating back afterward uses
the normal back transition. Effects start without waiting for
animation.

Stable screen IDs: each reconstructed screen entry has a
`ScreenId`, so two entries with the same route remain distinct.

Deep-link scheduling: the destination is scheduled at high
priority, ancestors at background priority, nearest ancestor
first and root last. Background ancestor loads wait until every
initial destination load has completed or failed, so a failed
destination does not block ancestors forever. Platforms must not
start an effect whose prerequisites are still outstanding; they
can use `EffectTracker::is_ready` or check
`prerequisite_effect_ids` against active effects.

Back navigation: loads owned by removed screens are cancelled.
If the newly visible screen has an unfinished load, it is
promoted to high priority and its prerequisites are cleared.
`reconcile_screen_effects_on_back` computes those cancellations
and priority changes.

Bindings: the new types are exported through the optional UniFFI
and WASM features. Sample outcomes carry `effect_schedules` and
`priority_changes`. `reconstructed_stack_routes` /
`reconstructedStackRoutes` exposes `SerializedReconstructedStack`.

Golden fixtures for this behavior are
`crates/aid-mvvm-core/fixtures/golden/effect_scheduling_sequence.json`,
`crates/aid-mvvm-router/fixtures/golden/deep_link_stack_sequence.json`,
and
`crates/aid-mvvm-router/fixtures/golden/tab_workspace_deep_link_stack_sequence.json`.
Update them only through `scripts/update-goldens.sh`.

Finishing: finish a child with `tree.finish(coordinator_id, reason,
cleanup_events, handler)`, using `CoordinatorFinishReason::Completed`
or `Cancelled`. Finishing cascades to descendants, and the root cannot
be finished. `tree.apply_event(...)` applies a navigation event
directly and does not finish coordinators by itself, so when a
platform Back event dismisses the screen of a child flow, the app
finishes that child explicitly.

Coordinators and guards stay synchronous and do no I/O. They do not
cross the bindings. Platforms still render the router's current
navigation state, read from `tree.navigation()`, converted into a
concrete navigation record for the snapshot. `CoordinatorId`,
`CoordinatorInfo`, `CoordinatorOutcome`, and the other concrete
coordinator records have the optional binding derives.

The sample does not do this yet. It has no coordinators or guards;
`src/navigation.rs` implements `Route` for its single `SampleRoute`,
and its reducer maps navigation actions directly through
`reduce_navigation`. It parses deep links with
`aid_mvvm_router::parse_deep_link::<SampleRoute>` and pushes the
resulting route.

### Sample client-core implementation

The sample client-core implements hierarchical deep links for the
items feature. The four hierarchical routes, with the
`aid-sample://` scheme, are `/collections`,
`/collections/{id}`, `/collections/{id}/items/{item}`, and
`/collections/{id}/items/{item}/details/{detail}`; manual downward
navigation uses `OpenCollections`, `OpenCollection`,
`OpenCollectionItem`, and `OpenCollectionItemDetail`. The existing
`List` and `Detail` routes stay intact. Each screen entry carries a
`ScreenEntryState` with a `ScreenLoadStatus` of `Idle`, `Loading`,
`Empty`, `Loaded`, or `Error`, and `RetryScreen` reloads one entry.
Rust builds `LoadScreen` requests and parses responses through
`ResponseParser`.

Loading order: the destination loads first at `High` priority;
ancestors load at `Background` priority, nearest first, gated by
`prerequisite_effect_ids` on the destination load, with no duplicate
startup loads. `ReplaceDeepLink` replaces the stack and cancels
stale loads; `Back` cancels the removed screen's load and emits
`priority_changes` promoting the revealed screen to `High` with
`clear_prerequisites: true`; `CloseTab` cancels all loads in that
tab. Late or stale results are ignored and results land only in
their owning screen entry. `OpenDeepLink` focuses an existing tab
showing the destination or opens a new tab with the full
reconstructed stack; `RestoreTabs` restores the full stack and
reloads with the visible screen first.

The sample ships a deterministic bundled dataset,
`bundled_hierarchy_response` (`bundledHierarchyResponse` in
bindings). Ten golden fixtures under
`samples/sample-client-core/fixtures/items/` cover the hierarchy;
update them with `scripts/update-goldens.sh items` and replay them
through Rust, UniFFI Swift and Kotlin, and WASM. The
`multi-level-deep-link` demo tour scene exercises the same flow;
update it with `scripts/update-goldens.sh demo`.

Platforms execute the scheduling metadata as follows: hold any
effect whose `prerequisite_effect_ids` are still in flight until
every prerequisite finishes or fails, or is cleared by a priority
change; map `High` vs `Background` priority to platform execution
(Swift `Task(priority: .userInitiated)` vs `.utility`/`.background`
on iOS/macOS, Kotlin coroutine dispatchers or priority queues on
Android, `fetch` `priority: "high"` vs `"low"` or a deferred queue
on Web); cancel in-flight tasks or requests whose IDs appear in
`cancelled_effects`; and promote or unblock queued effects when
`priority_changes` arrives on `Back`.

## Binding type shapes

Follow the shapes recorded by the bindings spike (link
[bindings spike report](bindings-spike-report.md)):

- Types that cross the bindings are concrete, owned, and
  lifetime-free. Generic types and generic exported functions are
  rejected by both UniFFI and wasm-bindgen, and plain trait objects
  (`Box<dyn Trait>`) are rejected. Export concrete types from the
  app crate.
- Records (`struct`) become Swift structs, Kotlin data classes,
  and TypeScript interfaces. Enums with unit and named-field
  variants become Swift enums, Kotlin sealed classes, and
  TypeScript discriminated unions tagged with `kind`
  (`#[serde(tag = "kind", rename_all = "snake_case")]`). An
  internally tagged unit variant is sent as `{ kind: "..." }`, not
  as a plain string.
- Typed errors: UniFFI maps them to thrown errors (Swift error
  enum, Kotlin `*Exception`). WASM throws a plain object tagged
  with `kind`, for example `{ kind: "empty_item_id" }`; invalid
  WASM binding input throws `{ kind: "invalid_argument",
  message }`.
- Observers: a UniFFI callback interface on native targets
  (`AppStateObserver` in the sample) and a JavaScript function on
  WASM.
- Lists and optionals: `Vec<T>` and `Option<T>` become Swift `[T]`
  and `T?`, Kotlin `List<T>` and `T?`, and TypeScript `T[]` and
  `T | undefined`. A Rust `None` arrives in JavaScript as
  `undefined`. `Vec<u8>` becomes Swift `Data`, Kotlin `ByteArray`,
  and TypeScript `number[]`.
- The facade is generic-free and has the same method set on
  UniFFI and WASM: constructor, config, snapshot, navigation
  state, active effect IDs, dispatch, submit effect result,
  submit API response, add observer, remove observer, and close.

## Binding features

- The framework binding features are optional and disabled by
  default. `aid-mvvm-core` and `aid-mvvm-router` each have
  `uniffi` (native) and `wasm` (which enables `tsify` and
  `wasm-bindgen`) features, with `default = []`.
- They apply only to concrete framework-owned types that cross
  the boundary, such as `EffectId`, `CancelEffect`,
  `ApiRequest`, `ApiMethod`, `Header`, `ApiResponse`,
  `ObserverId`, and router types such as `TabId`,
  `ModalPresentation`, and `SerializedRoute`. Generic internal
  types stay plain Rust.
- The client-core enables the native feature (`uniffi`) for
  native builds and the WASM feature (`wasm`) for WASM, using
  target-specific dependencies. The sample does this:

  ```toml
  [target.'cfg(not(target_arch = "wasm32"))'.dependencies]
  aid-mvvm-core = { path = "../../crates/aid-mvvm-core", features = ["uniffi"] }
  aid-mvvm-router = { path = "../../crates/aid-mvvm-router", features = ["uniffi"] }

  [target.'cfg(target_arch = "wasm32")'.dependencies]
  aid-mvvm-core = { path = "../../crates/aid-mvvm-core", features = ["wasm"] }
  aid-mvvm-router = { path = "../../crates/aid-mvvm-router", features = ["wasm"] }
  ```

  An app repository replaces the path with its pinned framework
  dependency (see versioning).
- The client-core's own build generates and includes the
  framework's Swift and Kotlin files with the app's bindings.
  The sample generates with `crate_filter: None`, so app and
  framework bindings come from the single compiled library.
  Generation writes `swift/`, `kotlin/`, and `python/` folders;
  the Swift and Kotlin outputs include the app file plus
  `aid_mvvm_core` and `aid_mvvm_router` files.
- Swift files compile in the same module. Kotlin builds include
  each generated framework package.
- The framework's default build stays free of binding
  dependencies; the repository README lists the verification
  checks that confirm this.

## Binding generation

- Each app ships one Rust binary from its `<prefix>-client-core`.
  The platform libraries wrap those app-generated bindings and
  do not bundle a separate framework binary.
- Native library:
  `cargo build --manifest-path samples/sample-client-core/Cargo.toml --lib --locked`
  produces one native `cdylib` (`libsample_client_core`).
- UniFFI Swift and Kotlin bindings:
  `samples/sample-client-core/scripts/generate-bindings.sh --out-dir <dir>`
  builds the `cdylib`, locates it, and runs the
  `generate-bindings` binary (feature `bindgen-cli`, UniFFI
  0.33.0), which writes `swift/`, `kotlin/`, and `python/`.
  Python bindings are used by the conformance check on Linux.
- Kotlin-only renames are configured in the `[bindings.kotlin.rename]`
  section of each crate's `uniffi.toml`
  (`crates/aid-mvvm-core/uniffi.toml`,
  `crates/aid-mvvm-router/uniffi.toml`, and
  `samples/sample-client-core/uniffi.toml`). Kotlin exposes
  `SampleApp.close` and `ItemsApp.close` as `closeScreen`, because
  UniFFI Kotlin objects already implement `AutoCloseable.close()`.
  `AutoCloseable.close()` still releases the native object. Kotlin
  exposes conflicting error variant fields named `message` as
  `detail`, because Kotlin exceptions already have
  `Throwable.message`. The affected variants are `CoreError`
  `InvalidApiRequest` and `ResponseParseFailed`,
  `CoordinatorError` `InvalidCoordinatorTree`, `DeepLinkError`
  `Malformed`, `RouterError` `RouteDeserializationFailed`,
  `ItemsError` `InvalidConfig`, and `SampleError` `InvalidConfig`
  and `Domain`. Rust, Swift, Python, and WASM keep the original
  names, and serialized JSON is unchanged. Application
  client-core crates can use the same `[bindings.kotlin.rename]`
  configuration for their own Kotlin collisions. UniFFI reads
  each crate's `uniffi.toml` when it can locate that crate through
  cargo metadata; run a standard generator from the client-core
  crate directory. The sample generator explicitly supplies these
  crate roots and works from any directory.
- Apple XCFramework: the `<prefix>-client-core` repository
  builds its own `cdylib`/`staticlib` for the Apple targets
  (iOS device arm64, iOS simulator arm64 and x86_64, and
  macOS arm64 and x86_64), combines them into one
  XCFramework, and packages it with the generated Swift
  sources and FFI headers. The Swift platform library wraps
  this XCFramework. The `<prefix>-client-core` repository
  publishes the XCFramework and Swift package artifacts for
  each tagged release; see
  [Client-core release packaging](#client-core-release-packaging).
  The sample builds the XCFramework with
  `scripts/package-xcframework.sh`, and the framework
  itself still has no XCFramework build script.
- Android libraries: the `<prefix>-client-core` repository
  cross-compiles its own library for each Android ABI
  (arm64-v8a, armeabi-v7a, x86_64) and packages the `.so`
  files with the generated Kotlin sources in the Android
  library (AAR) that the Kotlin platform library wraps.
  The `<prefix>-client-core` repository publishes the AAR
  for each tagged release; see
  [Client-core release packaging](#client-core-release-packaging).
  The sample does not build Android libraries yet, and the
  framework has no Android build script yet.
- WASM/TypeScript package: the `<prefix>-client-core`
  repository builds and publishes this package for each
  tagged release; see
  [Client-core release packaging](#client-core-release-packaging).
  ```sh
  samples/sample-client-core/scripts/build-wasm-bindings.sh \
    [--out-dir DIR] [--target nodejs|bundler|web]
  ```
  builds the release `wasm32-unknown-unknown` library and runs
  wasm-bindgen with `--typescript`. It uses a wasm-bindgen CLI
  whose version matches the wasm-bindgen crate in `Cargo.lock`
  and fails if no matching CLI can be obtained. Distribute
  the whole output directory together:
  `sample_client_core.js`, `sample_client_core.d.ts`,
  `sample_client_core_bg.wasm`, `sample_client_core_bg.wasm.d.ts`,
  and the `snippets/` directory, because the generated
  JavaScript loads a helper from `snippets/`.
- Generated bindings under `samples/*/generated/aid/**` can be
  committed; the rest of `samples/sample-client-core/generated/`
  stays ignored.
- Kotlin bindings are now compiled by the Kotlin CI workflow, but
  are not executed there. Swift bindings are generated on Linux
  and are not compiled there.

For React, see `packages/react` and its
[README](../packages/react/README.md), which wraps app-generated
WASM bindings with React hooks.

For Next.js, see `packages/next` and its
[README](../packages/next/README.md), which provides the Next.js
App Router adapter built on `@aid-mvvm/react`.

## Generator: aid-mvvm-generate

The `aid-mvvm-generate` binary in `crates/aid-mvvm-generate` is
non-interactive and has two subcommands:

```sh
cargo run --locked -p aid-mvvm-generate -- generate --manifest samples/sample-client-core/generation.toml
cargo run --locked -p aid-mvvm-generate -- check --manifest samples/sample-client-core/generation.toml
```

`generation.toml` lists route source files and enum names
(`SampleRoute`, `ItemsRoute`), event source files and enum names
(`SampleEvent`, `ItemsEvent`), the OpenAPI document
(`samples/sample-client-core/openapi/catalog.json`), and the
output directory (`generated/aid`).

`generate` produces, under `samples/*/generated/aid/**`:

- Swift and Kotlin UniFFI bindings for the sample app binary,
  including generated framework Swift and Kotlin files for
  `aid-mvvm-core` and `aid-mvvm-router`, reusing the
  library-mode UniFFI generation used by
  `samples/sample-client-core/src/bin/generate_bindings.rs`.
  No separate framework platform binary is created.
- TypeScript/WASM bindings, reusing the approach of
  `samples/sample-client-core/scripts/build-wasm-bindings.sh`,
  including resolving a wasm-bindgen CLI matching `Cargo.lock`.
- One central Rust route and event registry parsed from the
  typed enum sources, with stable snake_case route names and a
  `Back` event for back navigation.
- Rust API DTOs from the OpenAPI document using the `typify`
  crate.

Every generated text file is prepended with
`@generated by aid-mvvm-generate. Do not edit.` in the language
comment syntax. Generated output under
`samples/*/generated/aid/**` can be committed; the rest of
`samples/sample-client-core/generated/` stays ignored.

The generated WASM binary
(`samples/sample-client-core/generated/aid/wasm/*.wasm`) is not
committed and is excluded from the drift check, because it embeds
machine-specific paths. The generated TypeScript and JavaScript WASM
bindings remain committed and are checked by `check`.

`check` regenerates into a scratch directory under
`CARGO_TARGET_DIR`, the crate target directory, or `TMPDIR`,
compares regenerated files with committed generated files, and
exits non-zero on differences, missing files, or extra files.
It does not modify committed files. `scripts/verify.d/generated-drift.sh`
runs `aid-mvvm-generate check`, and `scripts/verify.sh` runs
`scripts/verify.d/*.sh`.

Sample code that uses the generated DTOs lives in
`src/api_example.rs` behind the `generated-dtos` feature, so the
default build does not depend on uncommitted generated output.
Run it with `cargo test --locked --features generated-dtos` after
generating.

## Client-core release packaging

Each `<prefix>-client-core` repository builds and
publishes its own native artifacts for every tagged
release, as a GitHub Release in that same repository.
The client-core links the framework crates and produces
the app's single Rust library and its bindings. The
framework itself still publishes only source releases;
see [releasing](releasing.md) for that process. This
repository's releases also attach the sample client-core
WASM tarball as the sample's packaging demonstration. App
repositories and platform libraries consume these
artifacts.

This section defines the standard. The sample packages the
WASM/TypeScript npm tarball with `scripts/pack-wasm-npm.sh`, the
Android AAR with `scripts/package-android-aar.sh`, and the
XCFramework with its Swift package with
`scripts/package-xcframework.sh`.

### Apple artifact

`<prefix>-client-core-vX.Y.Z.xcframework.zip` is the
XCFramework artifact name. The prefix and version are
replaced for each release. It
contains one XCFramework with slices for iOS devices,
iOS simulators, and macOS, plus the FFI headers.

The sample produces `sample-client-core-vX.Y.Z.xcframework.zip`
with `scripts/package-xcframework.sh`, which also writes the
SwiftPM checksum as
`sample-client-core-vX.Y.Z.xcframework.checksum` beside it, a
`Package.swift.snippet` with a remote binary target, a local
`sample-client-core` directory, and
`sample-client-core-vX.Y.Z-swift.zip`.

Also publish a Swift package archive named similarly
with the suffix `-swift.zip`, for example
`<prefix>-client-core-vX.Y.Z-swift.zip`. That archive
contains `Package.swift` and all generated Swift
sources, including the generated framework bindings.
`Package.swift` declares a remote binary target pointing
to the XCFramework zip of the same release, with the
checksum computed by SwiftPM, and a library target that
compiles all generated Swift sources and depends on
that binary target.

### Android artifact

`<prefix>-client-core-vX.Y.Z.aar` is the Android
artifact name. The prefix and version are replaced
for each release. Inside, `jni/`
holds one directory per supported ABI (`arm64-v8a`,
`armeabi-v7a`, `x86_64`), each with the client-core
`.so` library. `classes.jar` holds the compiled
generated Kotlin, including the framework bindings,
and the generated Kotlin sources are in the `sources/`
directory. The AAR includes `AndroidManifest.xml`.

The sample produces `sample-client-core-vX.Y.Z.aar` with
`scripts/package-android-aar.sh`.

### WASM/TypeScript artifact

`<prefix>-client-core-vX.Y.Z-wasm.tgz` is the
WASM/TypeScript artifact name. The prefix and version
are replaced for each release. Its `package/`
directory contains `package.json` and the entire
wasm-bindgen output: JavaScript, TypeScript
declarations, the `.wasm` file and its declarations,
and the `snippets/` directory. The package should
document which wasm-bindgen target it was built for.

The sample produces `sample-client-core-vX.Y.Z-wasm.tgz`
with `scripts/pack-wasm-npm.sh`, built for the `nodejs`
wasm-bindgen target by default, and the package
description records the target.

Also attach `SHA256SUMS` with the checksum of every
release asset.

### Versioning

The client-core uses tags of the form `vX.Y.Z`. The
tag, the client-core `Cargo.toml` version, and the
versions of all artifacts (npm package version,
Android artifact version, Swift package release) must
match, and the release workflow fails on a mismatch.
The client-core version is independent of the
framework version; each client-core release records
the framework crates it pins in its committed
lockfile. Never overwrite a published release or move
its tag.

### Pinning

App repositories pin all Apple, Android, and web apps
that share a client-core to one exact client-core
release, download its assets, and verify `SHA256SUMS`
before using them.

For Apple, commit the extracted Swift package or pin
a SwiftPM package to the exact version, and keep the
binary target checksum; record it in
`Package.resolved` when using a remote SwiftPM
dependency. For Android, consume an exact version
from a Maven repository, or commit the verified AAR
and reference that file in Gradle. For web, install
the exact version or the release tarball URL and
commit `package-lock.json`.

To upgrade, change all platforms together, verify
checksums, and run the app tests. Private client-core
releases use the app organization's existing
authenticated access; never commit credentials.

### Local development

Developers can still build from source without cutting
a release. Check out the client-core beside the app,
and optionally check out the framework beside the
client-core. Build the native library and generate
Swift, Kotlin, and WASM bindings with the client-core
scripts. See the [Binding generation](#binding-generation)
section for the sample commands.
Connect the outputs locally through a local SwiftPM
package path, a local Gradle project or local AAR,
and an npm file dependency. A client-core can use a
local framework checkout through an uncommitted Cargo
patch. Restore the pinned release dependencies before
committing app changes.

### CI

AAR and WASM packaging run on Linux. Only the
XCFramework job needs macOS; it runs on release tags
and `workflow_dispatch`, on a macOS runner chosen by
the app's organization. Pull request CI can stay
Linux-only. Manual `workflow_dispatch` runs are dry
runs that do not publish. Only the job that publishes
a tagged release needs write permission.

In .github/workflows/source-release.yml, the wasm-package job builds and
checks the sample's WASM tarball using a GitHub-hosted ubuntu-latest
runner. When a version tag is pushed, that tarball is added to the
corresponding GitHub Release. The android-package job, also on a
GitHub-hosted ubuntu-latest runner, builds the sample's Android AAR
and compiles the Gradle consumer on pull requests, manual runs, and
tag pushes. Pull requests and manual runs are dry runs; on a version
tag push, the publish job attaches the AAR to the GitHub Release,
and `SHA256SUMS` lists every release asset. The
`apple-xcframework` job, on a GitHub-hosted macos-26 runner, runs
only for release tag pushes and `workflow_dispatch`, not on pull
requests. On a version tag push, the publish job attaches the
XCFramework zip and the Swift package zip, and `SHA256SUMS`
lists every release asset. `workflow_dispatch` is a dry run.

## Versioning and compatibility

- Client-core repositories pin a framework version:
  depend on `aid-mvvm-core` and `aid-mvvm-router` at one
  exact released version or commit, record it in the
  lockfile (`--locked` builds), and upgrade both crates
  together. The framework crates share the workspace
  version, currently `0.1.2`. Framework source releases
  follow [releasing](releasing.md). The sample depends
  on the framework crates by path, so the sample does
  not pin a released version yet.
- Pin the binding tool versions too: UniFFI, wasm-bindgen, and
  tsify versions come from the lockfile, and the wasm-bindgen
  CLI must match the crate version.
- Regeneration is deterministic: generating bindings twice
  from the same sources, lockfile, and tool versions produces
  the same files.
- Apps verify that regeneration does not leave stale generated
  files: regenerate into a clean directory and compare with
  the committed generated files, failing on any difference or
  missing file, without rewriting committed files during
  verification. The sample implements this with
  `aid-mvvm-generate check` and
  `scripts/verify.d/generated-drift.sh`.
- Current state: the sample's binding generation test checks
  that Swift and Kotlin files are generated for the app and
  both framework crates, and checks for duplicate types,
  packages, and FFI symbols. A generated-file drift check
  comparing regenerated output with committed files now
  exists as `scripts/verify.d/generated-drift.sh`.

## Tests and verification

- Rust reducer tests live in separate files, not inline in
  production files. In the per-feature layout they are
  `src/features/<feature>/tests/reducer.rs` and
  `tests/sequences.rs`, with public integration tests in
  `tests/<feature>_conformance.rs`. Test names describe the
  condition and expected outcome and do not contain ticket keys.
- JSON conformance scenarios use the golden sequence format
  (`schema_version: 1`) with `name`, optional `description`,
  `initial_state`, `initial_navigation`, and `steps`, each step
  with an optional `label`, an `input`, and an `expected`
  outcome. Sample sequences add one top-level `config` field,
  because the sample app is constructed from its config. Inputs
  are an event, an effect result, an API response, or closing
  the screen. Recorded outcomes include `state`, `effects`,
  `cancelled_effects` when non-empty, `navigation`, `ignored`,
  `queued`, and `error` when the call fails.
- Every client-core repository provides a single
  `scripts/verify.sh`, consistent with the framework's
  verification command and its deterministic tests. It never
  rewrites files, lockfiles, or golden fixtures. Golden
  fixtures change only through an explicit update command, as
  the framework's `scripts/update-goldens.sh` does.
- Checks required now, as the sample runs them from
  `scripts/verify.d/sample-client-core.sh` inside the
  framework's `scripts/verify.sh`:
  - `cargo fmt --check`, `cargo clippy --all-targets
    --all-features --locked -- -D warnings`, the library
    build, and `cargo test --locked` for the client-core crate.
  - Swift, Kotlin, and Python UniFFI binding generation from
    the compiled library, with checks for expected files and
    duplicate types and symbols.
  - `cargo clippy` for `wasm32-unknown-unknown`, the WASM
    binding build, Node.js tests of the generated WASM
    bindings, and a strict TypeScript check of the generated
    declarations with a pinned TypeScript compiler.
  - The cross-binding conformance check, which replays each
    fixture through native Rust, the generated Python UniFFI
    bindings, and the WASM bindings in Node.js, and fails on
    any difference in state, effects, navigation, cancelled
    effects, ignored, queued, or error.
  - The generated-file drift check in
    `scripts/verify.d/generated-drift.sh`, which runs
    `aid-mvvm-generate check` for the sample and fails on
    differences, missing files, or extra files without
    rewriting committed files.
- Checks added by later conformance work: shared conformance
  fixtures and a WebAssembly runner published so any app can
  run its own fixtures, including route serialization round
  trips and navigation guards; running the fixtures through
  the iOS Swift bindings; and running them through the
  Android Kotlin bindings. Kotlin bindings are compiled by the
  Kotlin CI workflow but are not executed there, and Swift
  bindings are not compiled or executed on the Linux CI runner
  today. The macOS status of the Swift bindings is recorded in
  the [bindings decision report](bindings-decision-report.md).
- The sample is organized by layer, so its tests are not yet
  in the per-feature test layout.

## Platform limits

- Minimum targets: iOS 16 or later with SwiftUI, Android with
  Jetpack Compose, Next.js on the web, and native macOS 13 or
  later with SwiftUI.
- iOS 16 uses `ObservableObject` rather than `@Observable`,
  because `@Observable` requires a newer OS version. A SwiftUI
  wrapper observes state snapshots delivered by the observer.
- Next.js server rendering uses a deterministic initial
  snapshot or a matching static shell, because WASM loaded
  only in client components does not render that state on the
  server. The server and the first client render must produce
  the same markup, and the client then applies snapshots from
  the WASM module.
- Swift observer protocols require `AnyObject, Sendable`;
  deliver updates on the main actor for SwiftUI. Kotlin
  generated records have mutable `var` fields; treat them as
  immutable snapshots and close or dispose app handles.
- WASM runs on the JavaScript thread. If an observer callback
  throws, the exception is rethrown asynchronously through
  `queueMicrotask`, and the dispatch still completes.

## Walkthrough: the sample client core

These steps use `samples/sample-client-core` from the root of
a checkout of this repository. Requirements: the Rust
toolchain pinned in `rust-toolchain.toml` (including the
`wasm32-unknown-unknown` target), Python 3, Node.js and npm,
and either a matching wasm-bindgen CLI, curl, or
`cargo install`.

1. Build the native library:

   ```sh
   cargo build --manifest-path samples/sample-client-core/Cargo.toml --lib --locked
   ```

   This compiles the client-core crate as a native library.

2. Run the client-core tests:

   ```sh
   cargo test --manifest-path samples/sample-client-core/Cargo.toml --locked
   ```

   This runs the Rust tests for the sample crate.

3. Generate UniFFI bindings:

   ```sh
   samples/sample-client-core/scripts/generate-bindings.sh \
     --out-dir samples/sample-client-core/generated
   ```

   Then list the output:

   ```sh
   find samples/sample-client-core/generated -type f | sort
   ```

   Each language output contains the app file and the
   `aid_mvvm_core` and `aid_mvvm_router` files. The Kotlin files
   are under `kotlin/uniffi/<crate>/`.

4. Build WASM bindings:

   ```sh
   samples/sample-client-core/scripts/build-wasm-bindings.sh --target nodejs
   ```

   Then `ls samples/sample-client-core/generated/wasm` shows
   the four files and `snippets/`.

5. Run the Node.js tests of the WASM bindings:

   ```sh
   WASM_BINDINGS_DIR="$PWD/samples/sample-client-core/generated/wasm" \
     node --test samples/sample-client-core/tests/wasm/*.test.cjs
   ```

   This exercises the generated WASM bindings from Node.js.
   `WASM_BINDINGS_DIR` must be an absolute path, because the test
   resolves a relative value against the test file's directory.

6. Type-check the generated declarations:

   ```sh
   samples/sample-client-core/scripts/check-wasm-types.sh
   ```

   This checks the generated TypeScript declarations with a
   pinned TypeScript compiler.

7. Replay the conformance fixtures through all three bindings:

   ```sh
   bash samples/sample-client-core/scripts/check-conformance.sh \
     "$PWD/samples/sample-client-core/generated" \
     "$PWD/samples/sample-client-core/generated/wasm"
   ```

   It prints `ok: conformance matches for native Rust, Python
   UniFFI, and WASM bindings`. Run it with `bash`, because the
   script is not executable, and pass absolute directories,
   because the WASM replay resolves a relative bindings
   directory against the script's directory.

8. Generate and check the committed generated output:

   ```sh
   cargo run --locked -p aid-mvvm-generate -- generate --manifest samples/sample-client-core/generation.toml
   cargo run --locked -p aid-mvvm-generate -- check --manifest samples/sample-client-core/generation.toml
   ```

   This writes Swift, Kotlin, and WASM bindings, the central
   registry, and API DTOs under
   `samples/sample-client-core/generated/aid/`, and then
   verifies that regeneration matches the committed files.

9. Run the full verification:

   ```sh
   scripts/verify.sh
   ```

   This runs the framework verification, including the sample
   client-core checks.

An app follows the same steps in its own
`<prefix>-client-core` repository, replacing the sample paths
with its own, and using the per-feature layout for new
features.

## Generating a client-core and features

The `aid` CLI generates client-core crates and features
non-interactively; all arguments are supplied on the command line:

```sh
cargo run -p aid-cli -- new-client-core --name <prefix> --dir <target-directory> [--framework-tag <tag>] [--framework-path <path>]
cargo run -p aid-cli -- new-feature --name <feature_name> --dir <client-core-directory>
```

`new-client-core` creates a `<prefix>-client-core` crate. By
default it depends on the framework crates at a pinned framework
release; `--framework-path` points at a local framework checkout
instead, and `--framework-tag` selects the pinned release tag.
`new-feature` adds a feature to an existing client-core directory.

Invalid names and path-traversal values are rejected. Generation
is deterministic: the same inputs produce identical file contents
in different directories. Generation refuses to overwrite existing
files and leaves the target directory unchanged when it refuses.

Navigation transitions are documented in [transitions.md](transitions.md).

## Follow-up framework work

The following are follow-ups, not implemented here:

- Deterministic generation of bindings, a central route and
  event registry, and API DTOs, with generated-file drift
  checks in `scripts/verify.sh`. These now exist for the sample
  via `aid-mvvm-generate` and `scripts/verify.d/generated-drift.sh`;
  shared conformance fixtures and runners for WASM, Swift, and
  Kotlin bindings remain follow-up work.
- The sample already demonstrates WASM/TypeScript package
  packaging with `scripts/pack-wasm-npm.sh`, Android AAR
  packaging with `scripts/package-android-aar.sh`, and
  XCFramework and Swift package packaging with
  `scripts/package-xcframework.sh`. Each client-core
  repository implements its own release packaging.
- Moving the sample to the per-feature layout, distinct ID
  types, and capability reporting.
