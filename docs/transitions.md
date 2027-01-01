# Navigation transitions

## Purpose

One shared mapping for every transition on iOS, Android, macOS, and web. Platforms execute animations. Rust resolves which transition applies and stays pure. Router state changes synchronously. Effects never wait for an animation.

This document describes the navigation transition contract implemented in `crates/aid-mvvm-router`. Coding agents should follow it exhaustively and should not invent APIs beyond the names and behavior documented here.

## Types

### `NavigationTransition`

`NavigationTransition` is distinct from the reducer `Transition`. It describes how a navigation change should be animated by the platform.

It is serialized with serde tag `"kind"` and `snake_case` variant names:

- `platform_default` — the platform chooses the transition.
- `none` — no animation.
- `slide` — with `direction` and optional `timing`. Directions are `leading`, `trailing`, `up`, and `down`.
- `fade` — with optional `timing`. This is a crossfade.
- `scale` — with optional `timing`.
- `zoom` — with `element_key` (a stable shared-element key) and optional `timing`.
- `custom` — with `name`, a required `fallback` of type `BuiltInTransition`, and optional `timing`.

### `BuiltInTransition`

`BuiltInTransition` has the variants `platform_default`, `none`, `slide`, `fade`, `scale`, and `zoom`. It cannot itself be `custom`. A `custom` transition always declares a built-in fallback so a platform without a registered implementation for the custom name can still animate the navigation change.

### `TransitionTiming`

`TransitionTiming` has three forms:

- `platform_default` — the platform chooses duration and curve.
- `duration` — `duration_ms` in `1..=5000` and `easing` of `linear`, `ease_in`, `ease_out`, or `ease_in_out`.
- `spring` — `response_ms` in `1..=5000` and `damping_ratio_bps` in `1..=20000`.

Invalid timing is `RouterError::InvalidTransitionTiming`. An empty zoom `element_key` is `RouterError::EmptyTransitionElementKey`. An empty custom `name` is `RouterError::EmptyCustomTransitionName`.

### `ResolvedNavigationTransition`

A resolved transition has these fields:

- `sequence_id` — monotonic, starting at `1`.
- `kind` — a `NavigationTransitionKind`.
- `transition` — a `NavigationTransition`.
- `direction` — `forward`, `reverse`, or `neutral`.
- `modal_presentation` — optional `ModalPresentation`.

### `NavigationTransitionKind`

The kinds are:

`push`, `pop`, `pop_to_root`, `pop_to_depth`, `replace`, `reset`, `present_modal`, `dismiss_modal`, `dismiss_all_modals`, `switch_tab`, `document_tab_open`, `document_tab_close`, `document_tab_reorder`, `document_tab_select`, `deep_link`, and `restore`.

### `ModalPresentation`

`ModalPresentation` keeps `sheet` and `full_screen`. Added presentations are:

- `configured_sheet` — with detents `medium`, `large`, `fraction` with `basis_points` in `1..=10000`, `fixed_height` in points, and `interactive_dismiss`.
- `popover` — with `anchor_key` and `adaptive_fallback`.
- `alert`.

## Precedence

For every kind except `deep_link` and `restore`, resolution follows this order:

1. Per-command override on `NavigationCommand` or `TabWorkspaceCommand`.
2. Per-route `Route::default_transition` for that kind.
3. For `pop`, `pop_to_root`, and `pop_to_depth`, if still unresolved, reverse the entering transition when one was recorded; otherwise reverse the route default for `push`.
4. For `dismiss_modal` and `dismiss_all_modals`, if still unresolved, reverse the entering transition when recorded; otherwise reverse the route default for `present_modal`.
5. App-wide `NavigationTransitionDefaults` for that kind.
6. Built-in default.

Deep links and restore use `none`, ignore per-route defaults and app-wide defaults. A per-command override is used only if one is supplied to the resolver; the deep-link and restore reducers do not supply one.

## Built-in defaults

- `push`: `platform_default`, `forward`. Platform push.
- `pop`, `pop_to_root`, `pop_to_depth`: `platform_default`, `reverse`. Reverse the entering transition.
- `present_modal`: `platform_default`, `forward`. Use the modal presentation style.
- `dismiss_modal` and `dismiss_all_modals`: `platform_default`, `reverse`. Reverse the presentation.
- `switch_tab`: `none`, `neutral`. An optional app default may be `fade`.
- `document_tab_open`: `platform_default`, `forward`. Animate the tab strip.
- `document_tab_close`: `platform_default`, `reverse`. Animate the tab strip.
- `document_tab_reorder`: `platform_default`, `neutral`. Animate the tab strip.
- `document_tab_select`: `none`, `neutral`. Switching document tabs is immediate.
- `replace` and `reset`: `fade` with `platform_default` timing, `neutral`. Crossfade.
- `deep_link` and `restore`: `none`, `neutral`.
- Initial render: `none`.

Rejected events and no-op events emit no new transition and do not advance `sequence_id`. A later successful change gets the next sequence id.

## Timing tokens

The three timing forms are:

- `platform_default` — the platform chooses duration and curve.
- `duration` — `duration_ms` in `1..=5000` and `easing` of `linear`, `ease_in`, `ease_out`, or `ease_in_out`.
- `spring` — `response_ms` in `1..=5000` and `damping_ratio_bps` in `1..=20000`.

Validation limits are the same as those listed under Types. Invalid timing is `RouterError::InvalidTransitionTiming`.

## Interruption rules

Rust does not keep animation state and does not persist transient animation state.

Each successful navigation change publishes a new resolved transition with a new `sequence_id`.

If another navigation change arrives while a platform animation is running, the platform interrupts the in-flight animation and starts the latest resolved transition from the current visual state.

The latest `sequence_id` wins. Older sequence ids are stale and must not be applied after a newer one.

A rejected or no-op event does not interrupt, because it emits no new transition.

During overlapping interruptions, more than two screens may be rendered only while those interruptions overlap. Otherwise a single stack renders at most two transitioning screens.

## Examples

The examples below use a small example route enum. They are compilable in spirit, with imports named.

### 1. A route default via `Route::default_transition`

    use aid_mvvm_router::{NavigationTransition, NavigationTransitionKind, Route, SerializedRoute};

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum AppRoute {
        Home,
        Detail,
    }

    impl Route for AppRoute {
        fn to_serialized(&self) -> SerializedRoute {
            match self {
                Self::Home => SerializedRoute::from_path("/home").expect("path"),
                Self::Detail => SerializedRoute::from_path("/detail").expect("path"),
            }
        }

        fn from_serialized(serialized: &SerializedRoute) -> Result<Self, aid_mvvm_router::RouterError> {
            match serialized.path.as_str() {
                "/detail" => Ok(Self::Detail),
                _ => Ok(Self::Home),
            }
        }

        fn default_transition(&self, kind: NavigationTransitionKind) -> Option<NavigationTransition> {
            match (self, kind) {
                (Self::Detail, NavigationTransitionKind::Push) => Some(NavigationTransition::Slide {
                    direction: aid_mvvm_router::SlideDirection::Leading,
                    timing: aid_mvvm_router::TransitionTiming::PlatformDefault,
                }),
                _ => None,
            }
        }
    }

### 2. A per-command override via NavigationEvent::with_transition or NavigationCommand::with_transition

    use aid_mvvm_router::{
        NavigationCommand, NavigationEvent, NavigationTransition, SlideDirection, TransitionTiming,
    };

    let event = NavigationEvent::Push { route: AppRoute::Detail };
    let command = event.with_transition(NavigationTransition::Slide {
        direction: SlideDirection::Trailing,
        timing: TransitionTiming::PlatformDefault,
    });
    let same = NavigationCommand::with_transition(
        NavigationEvent::Push { route: AppRoute::Detail },
        NavigationTransition::Fade {
            timing: TransitionTiming::PlatformDefault,
        },
    );

The per-command override takes precedence over the per-route default and app-wide defaults.

### 3. A custom transition with a named identifier and a built-in fallback

    use aid_mvvm_router::{BuiltInTransition, NavigationTransition, TransitionTiming};

    let custom = NavigationTransition::Custom {
        name: "hero_zoom".to_string(),
        fallback: BuiltInTransition::Fade,
        timing: TransitionTiming::PlatformDefault,
    };

The platform uses its registered native implementation named hero_zoom when one exists, and otherwise uses the declared built-in fallback, fade.

## Platform mapping table

| Transition | iOS | Android | macOS | web |
| --- | --- | --- | --- | --- |
| Push and pop | `NavigationStack` with edge swipe-back | Compose shared-axis slides with predictive back | Short slide or fade with trackpad back | Directional slides |
| Sheets, full-screen modals, popovers, alerts | Each platform's native presentation | Each platform's native presentation | Each platform's native presentation | Each platform's native presentation |
| Fixed tabs and document tabs | Preserve state. Fixed tab switch is immediate by default, optional fade. Document-tab open, close, and reorder animate the tab strip. Switching document tabs is immediate. | Preserve state. Fixed tab switch is immediate by default, optional fade. Document-tab open, close, and reorder animate the tab strip. Switching document tabs is immediate. | Preserve state. Fixed tab switch is immediate by default, optional fade. Document-tab open, close, and reorder animate the tab strip. Switching document tabs is immediate. | Preserve state. Fixed tab switch is immediate by default, optional fade. Document-tab open, close, and reorder animate the tab strip. Switching document tabs is immediate. |
| Replace and set root / reset | Crossfade | Crossfade | Crossfade | Crossfade |
| Zoom | iOS 18 navigation zoom; iOS 16 and 17 fallback | Compose shared elements | Matched or overlay animation | View Transitions |
| Deep links and restore | No animation | No animation | No animation | No animation |
| Custom | Registered native implementation named by the custom name, otherwise the declared built-in fallback | Registered native implementation named by the custom name, otherwise the declared built-in fallback | Registered native implementation named by the custom name, otherwise the declared built-in fallback | Registered native implementation named by the custom name, otherwise the declared built-in fallback |
| Slide directions | `leading` and `trailing` follow layout direction. In RTL, `leading` and `trailing` are mirrored. `up` and `down` are not mirrored. | `leading` and `trailing` follow layout direction. In RTL, `leading` and `trailing` are mirrored. `up` and `down` are not mirrored. | `leading` and `trailing` follow layout direction. In RTL, `leading` and `trailing` are mirrored. `up` and `down` are not mirrored. | `leading` and `trailing` follow layout direction. In RTL, `leading` and `trailing` are mirrored. `up` and `down` are not mirrored. |
| Scale and fade | Same shared kind on every platform, using the platform animation system | Same shared kind on every platform, using the platform animation system | Same shared kind on every platform, using the platform animation system | Same shared kind on every platform, using the platform animation system |
| None | No animation | No animation | No animation | No animation |

If the source element is missing for a zoom, use the platform fallback rather than failing navigation.

## Reduced motion and accessibility

Platform supplies the accessibility setting. Rust stays pure.

- iOS and macOS: `accessibilityReduceMotion`.
- Android: animator duration scale, and animations disabled.
- Web: `prefers-reduced-motion`.

When reduced motion is on, `resolve_reduced_motion` and `resolve_transition_for_reduced_motion` replace every transition except `none` with `fade`. `none` stays `none`. If the original timing is a duration of at most 150 ms, keep that duration and easing. Otherwise use `duration_ms` 150 and `ease_in_out`. Platform default and spring become 150 ms `ease_in_out`.

When Android animations are turned off (animator duration scale 0), use `none` instead of a crossfade.

After a transition, move screen-reader and keyboard focus to the destination, and hide outgoing screens from accessibility.

## Performance budgets

- 16.67 ms per frame at 60 Hz and 8.33 ms at 120 Hz.
- At least 99% of frames on time.
- No main-thread work of 50 ms or more during a transition.
- No FFI or WASM calls per animation frame.
- At most two transitioning screens rendered for a single stack, except during overlapping interruptions.

Tools:

- Apple: Xcode Instruments and `XCTOSSignpostMetric` or hitch metrics.
- Android: JankStats or frame metrics, and Macrobenchmark.
- Web: browser performance traces, `requestAnimationFrame`, and long-task or long-animation-frame observers.

The router transition resolution diagnostic reports the time to resolve a transition for a navigation change.

    cargo run -p aid-mvvm-router --bin transition_resolution_diagnostic --locked

## Conformance

The shared transition conformance fixture lives under `crates/aid-mvvm-router/fixtures/transitions/navigation_transitions.json` and follows [conformance fixtures](conformance-fixtures.md). Platform repositories copy that fixture and record the source commit they copied. The React and Next.js conformance tests replay the same fixture.
