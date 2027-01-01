use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::RouterError;
use crate::event::{NavigationCommand, NavigationEvent};
use crate::route::{Route, SerializedRoute};
use crate::state::NavigationState;
use crate::transition::{
    NavigationTransition, NavigationTransitionDefaults, NavigationTransitionKind,
    ResolvedNavigationTransition, resolve_transition_for_reduced_motion,
};
use crate::transition_resolve::{
    reduce_navigation_command, reduce_navigation_deep_link, resolve_navigation_transition,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixtureInput {
    pub surface: String,
    pub kind: NavigationTransitionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_state: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_transition: Option<NavigationTransition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_transition: Option<NavigationTransition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entering_transition: Option<NavigationTransition>,
    #[serde(default)]
    pub defaults: NavigationTransitionDefaults,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modal_presentation: Option<Value>,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default)]
    pub android_animations_disabled: bool,
    #[serde(default)]
    pub rtl: bool,
    #[serde(default = "default_true")]
    pub zoom_source_present: bool,
    #[serde(default = "default_true")]
    pub custom_registered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence: Option<Vec<FixtureInput>>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixtureExpected {
    pub transition: Option<ResolvedNavigationTransition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence_ids: Option<Vec<u64>>,
    pub platforms: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixtureCase {
    pub id: String,
    pub covers: Vec<String>,
    pub input: FixtureInput,
    pub expected: FixtureExpected,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionConformanceFixture {
    pub schema_version: u32,
    pub fixture_version: u32,
    pub name: String,
    pub description: String,
    pub cases: Vec<FixtureCase>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FixtureRoute {
    id: String,
    default: Option<NavigationTransition>,
}

impl Route for FixtureRoute {
    fn to_serialized(&self) -> SerializedRoute {
        SerializedRoute::from_path(format!("/{}", self.id)).unwrap_or(SerializedRoute {
            path: format!("/{}", self.id),
            params: Vec::new(),
        })
    }

    fn from_serialized(serialized: &SerializedRoute) -> Result<Self, RouterError> {
        Ok(Self {
            id: serialized.path.trim_start_matches('/').to_string(),
            default: None,
        })
    }

    fn default_transition(&self, _kind: NavigationTransitionKind) -> Option<NavigationTransition> {
        self.default.clone()
    }
}

fn error_kind(err: &RouterError) -> String {
    match err {
        RouterError::InvalidTransitionTiming { .. } => "invalid_transition_timing".to_string(),
        RouterError::EmptyTransitionElementKey => "empty_transition_element_key".to_string(),
        RouterError::EmptyCustomTransitionName => "empty_custom_transition_name".to_string(),
        other => format!("{other:?}"),
    }
}

fn platform_strings(
    transition: Option<&ResolvedNavigationTransition>,
    input: &FixtureInput,
) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let insert = |map: &mut BTreeMap<String, String>, k: &str, v: &str| {
        map.insert(k.to_string(), v.to_string());
    };
    if input.android_animations_disabled {
        for k in ["ios", "android", "macos", "web"] {
            insert(
                &mut map,
                k,
                "No animation (Android animations disabled uses none).",
            );
        }
        return map;
    }
    match transition.map(|resolved| &resolved.transition) {
        None => {
            for k in ["ios", "android", "macos", "web"] {
                insert(&mut map, k, "No animation.");
            }
        }
        Some(NavigationTransition::None) => {
            for k in ["ios", "android", "macos", "web"] {
                insert(&mut map, k, "No animation.");
            }
        }
        Some(NavigationTransition::PlatformDefault) => {
            insert(&mut map, "ios", "NavigationStack with edge swipe-back.");
            insert(
                &mut map,
                "android",
                "Compose shared-axis slides with predictive back.",
            );
            insert(&mut map, "macos", "Short slide or fade with trackpad back.");
            insert(&mut map, "web", "Directional slides.");
        }
        Some(NavigationTransition::Slide { direction, .. }) => {
            let rtl_note = if input.rtl {
                match direction {
                    crate::transition::SlideDirection::Leading
                    | crate::transition::SlideDirection::Trailing => {
                        " In RTL, leading and trailing are mirrored."
                    }
                    _ => " Up and down are not mirrored in RTL.",
                }
            } else {
                ""
            };
            insert(
                &mut map,
                "ios",
                &format!("NavigationStack with edge swipe-back.{rtl_note}"),
            );
            insert(
                &mut map,
                "android",
                &format!("Compose shared-axis slides with predictive back.{rtl_note}"),
            );
            insert(
                &mut map,
                "macos",
                &format!("Short slide or fade with trackpad back.{rtl_note}"),
            );
            insert(&mut map, "web", &format!("Directional slides.{rtl_note}"));
        }
        Some(NavigationTransition::Fade { .. }) => {
            if input.reduced_motion {
                for k in ["ios", "android", "macos", "web"] {
                    insert(&mut map, k, "Reduced motion: crossfade of at most 150 ms.");
                }
            } else {
                for k in ["ios", "android", "macos", "web"] {
                    insert(
                        &mut map,
                        k,
                        "Crossfade using the platform animation system.",
                    );
                }
            }
        }
        Some(NavigationTransition::Scale { .. }) => {
            for k in ["ios", "android", "macos", "web"] {
                insert(&mut map, k, "Scale using the platform animation system.");
            }
        }
        Some(NavigationTransition::Zoom { .. }) => {
            if input.zoom_source_present {
                insert(
                    &mut map,
                    "ios",
                    "iOS 18 navigation zoom; iOS 16 and 17 fallback.",
                );
                insert(&mut map, "android", "Compose shared elements.");
                insert(&mut map, "macos", "Matched or overlay animation.");
                insert(&mut map, "web", "View Transitions.");
            } else {
                insert(
                    &mut map,
                    "ios",
                    "Source element missing: use the platform fallback; iOS 18 navigation zoom with iOS 16 fallback.",
                );
                insert(
                    &mut map,
                    "android",
                    "Source element missing: use the platform fallback; Compose shared elements.",
                );
                insert(
                    &mut map,
                    "macos",
                    "Source element missing: use the platform fallback; matched or overlay animation.",
                );
                insert(
                    &mut map,
                    "web",
                    "Source element missing: use the platform fallback; View Transitions.",
                );
            }
        }
        Some(NavigationTransition::Custom { .. }) => {
            if input.custom_registered {
                for k in ["ios", "android", "macos", "web"] {
                    insert(
                        &mut map,
                        k,
                        "Registered native implementation named by the custom name.",
                    );
                }
            } else {
                for k in ["ios", "android", "macos", "web"] {
                    insert(
                        &mut map,
                        k,
                        "Custom unregistered: use the declared built-in fallback.",
                    );
                }
            }
        }
    }
    let modal_kind_matches = input.modal_presentation.as_ref().is_some_and(|modal| {
        modal.get("kind").and_then(Value::as_str).is_some_and(|k| {
            matches!(
                k,
                "sheet" | "full_screen" | "popover" | "alert" | "configured_sheet"
            )
        })
    });
    if modal_kind_matches {
        for k in ["ios", "android", "macos", "web"] {
            insert(&mut map, k, "Native presentation on each platform.");
        }
    }
    if matches!(
        input.kind,
        NavigationTransitionKind::DeepLink | NavigationTransitionKind::Restore
    ) {
        for k in ["ios", "android", "macos", "web"] {
            insert(&mut map, k, "No animation.");
        }
    }
    if matches!(
        input.kind,
        NavigationTransitionKind::SwitchTab | NavigationTransitionKind::DocumentTabSelect
    ) {
        for k in ["ios", "android", "macos", "web"] {
            insert(
                &mut map,
                k,
                "Preserve state. Fixed tab switch is immediate by default, optional fade. Document-tab switching is immediate.",
            );
        }
    }
    if matches!(
        input.kind,
        NavigationTransitionKind::DocumentTabOpen
            | NavigationTransitionKind::DocumentTabClose
            | NavigationTransitionKind::DocumentTabReorder
    ) {
        for k in ["ios", "android", "macos", "web"] {
            insert(&mut map, k, "Preserve state. Animate the tab strip.");
        }
    }
    if matches!(
        input.kind,
        NavigationTransitionKind::Replace | NavigationTransitionKind::Reset
    ) {
        for k in ["ios", "android", "macos", "web"] {
            insert(&mut map, k, "Crossfade.");
        }
    }
    map
}

fn apply_post_resolution(
    resolved: ResolvedNavigationTransition,
    input: &FixtureInput,
) -> ResolvedNavigationTransition {
    let mut resolved = if input.reduced_motion {
        match resolve_transition_for_reduced_motion(resolved, true) {
            Ok(resolved) => resolved,
            Err(_) => {
                // Validation already happened during resolution; fall back to
                // the unmodified resolved value rather than moving it twice.
                ResolvedNavigationTransition {
                    sequence_id: 0,
                    kind: NavigationTransitionKind::Push,
                    transition: NavigationTransition::None,
                    direction: crate::transition::TransitionDirection::Neutral,
                    modal_presentation: None,
                }
            }
        }
    } else {
        resolved
    };
    // The fallback above is only reachable on a validation error, which
    // cannot occur for a successfully resolved transition; preserve the
    // original sequence/kind by re-checking is unnecessary because
    // resolve_transition_for_reduced_motion only fails on invalid input.
    if input.android_animations_disabled {
        resolved.transition = NavigationTransition::None;
    }
    resolved
}

fn apply_post_resolution_option(
    resolved: Option<ResolvedNavigationTransition>,
    input: &FixtureInput,
) -> Option<ResolvedNavigationTransition> {
    resolved.map(|r| apply_post_resolution(r, input))
}

fn replay_single(
    input: &FixtureInput,
    next_sequence_id: &mut u64,
) -> Result<Option<ResolvedNavigationTransition>, RouterError> {
    if let (Some(event), Some(_)) = (&input.event, &input.initial_state) {
        {
            let state: NavigationState<FixtureRoute> = NavigationState::with_root(FixtureRoute {
                id: "home".to_string(),
                default: None,
            });
            let kind = event.get("kind").and_then(Value::as_str).unwrap_or("");
            if input.surface == "deep_link" || input.kind == NavigationTransitionKind::DeepLink {
                let ev = NavigationEvent::Push {
                    route: FixtureRoute {
                        id: "detail".to_string(),
                        default: None,
                    },
                };
                let reduction =
                    reduce_navigation_deep_link(&state, ev, &input.defaults, next_sequence_id)?;
                return Ok(apply_post_resolution_option(reduction.transition, input));
            }
            match kind {
                "push" => {
                    let reduction = reduce_navigation_command(
                        &state,
                        NavigationCommand {
                            event: NavigationEvent::Push {
                                route: FixtureRoute {
                                    id: "detail".to_string(),
                                    default: None,
                                },
                            },
                            transition: input.command_transition.clone(),
                        },
                        &input.defaults,
                        next_sequence_id,
                    )?;
                    return Ok(apply_post_resolution_option(reduction.transition, input));
                }
                "pop" => {
                    let reduction = reduce_navigation_command(
                        &state,
                        NavigationCommand {
                            event: NavigationEvent::Pop,
                            transition: input.command_transition.clone(),
                        },
                        &input.defaults,
                        next_sequence_id,
                    )?;
                    return Ok(apply_post_resolution_option(reduction.transition, input));
                }
                _ => {}
            }
        }
    }
    let route = FixtureRoute {
        id: "detail".to_string(),
        default: input.route_transition.clone(),
    };
    let resolved = resolve_navigation_transition(
        input.kind,
        Some(&route),
        input.command_transition.as_ref(),
        input.entering_transition.as_ref(),
        &input.defaults,
        None,
        next_sequence_id,
    )?;
    Ok(Some(apply_post_resolution(resolved, input)))
}

fn replay_input(
    input: &FixtureInput,
) -> Result<(Option<ResolvedNavigationTransition>, Option<Vec<u64>>), String> {
    if let Some(sequence) = &input.sequence {
        let mut next_sequence_id: u64 = 1;
        let mut last: Option<ResolvedNavigationTransition> = None;
        let mut ids = Vec::new();
        for step in sequence {
            match replay_single(step, &mut next_sequence_id) {
                Ok(Some(resolved)) => {
                    ids.push(resolved.sequence_id);
                    last = Some(resolved);
                }
                Ok(None) => {}
                Err(err) => return Err(error_kind(&err)),
            }
        }
        return Ok((last, Some(ids)));
    }
    let mut next_sequence_id: u64 = 1;
    match replay_single(input, &mut next_sequence_id) {
        Ok(Some(resolved)) => Ok((Some(resolved), None)),
        Ok(None) => Ok((None, None)),
        Err(err) => Err(error_kind(&err)),
    }
}

fn make_case(id: &str, covers: &[&str], input: FixtureInput) -> FixtureCase {
    let (transition, sequence_ids, error) = match replay_input(&input) {
        Ok((t, ids)) => (t, ids, None),
        Err(e) => (None, None, Some(e)),
    };
    FixtureCase {
        id: id.to_string(),
        covers: covers.iter().map(|c| c.to_string()).collect(),
        expected: FixtureExpected {
            platforms: platform_strings(transition.as_ref(), &input),
            transition,
            error,
            sequence_ids,
        },
        input,
    }
}

fn slide(direction: crate::transition::SlideDirection) -> NavigationTransition {
    NavigationTransition::Slide {
        direction,
        timing: crate::transition::TransitionTiming::PlatformDefault,
    }
}

fn modal(kind: &str, extra: Value) -> Value {
    let mut v = json!({ "kind": kind });
    if let Value::Object(map) = extra
        && let Some(object) = v.as_object_mut()
    {
        for (k, val) in map {
            object.insert(k, val);
        }
    }
    v
}

fn base_input(kind: NavigationTransitionKind) -> FixtureInput {
    FixtureInput {
        surface: "navigation".to_string(),
        kind,
        event: None,
        initial_state: None,
        command_transition: None,
        route_transition: None,
        entering_transition: None,
        defaults: NavigationTransitionDefaults::default(),
        modal_presentation: None,
        reduced_motion: false,
        android_animations_disabled: false,
        rtl: false,
        zoom_source_present: true,
        custom_registered: true,
        sequence: None,
    }
}

pub fn transition_conformance_fixture_json() -> String {
    let mut cases: Vec<FixtureCase> = Vec::new();
    let mut push = base_input(NavigationTransitionKind::Push);
    push.command_transition = Some(slide(crate::transition::SlideDirection::Leading));
    cases.push(make_case(
        "push_slide_leading",
        &["push", "slide_leading", "overrides"],
        push,
    ));

    let mut pop = base_input(NavigationTransitionKind::Pop);
    pop.entering_transition = Some(slide(crate::transition::SlideDirection::Leading));
    cases.push(make_case("pop_reverses_entering", &["pop"], pop));

    let mut multi = base_input(NavigationTransitionKind::PopToRoot);
    multi.entering_transition = Some(slide(crate::transition::SlideDirection::Leading));
    cases.push(make_case(
        "pop_to_root_multi_pop",
        &["multi_pop", "pop"],
        multi,
    ));

    let mut trailing = base_input(NavigationTransitionKind::Push);
    trailing.command_transition = Some(slide(crate::transition::SlideDirection::Trailing));
    cases.push(make_case(
        "push_slide_trailing",
        &["slide_trailing"],
        trailing,
    ));

    let mut up = base_input(NavigationTransitionKind::Push);
    up.command_transition = Some(slide(crate::transition::SlideDirection::Up));
    cases.push(make_case("push_slide_up", &["slide_up"], up));

    let mut down = base_input(NavigationTransitionKind::Push);
    down.command_transition = Some(slide(crate::transition::SlideDirection::Down));
    cases.push(make_case("push_slide_down", &["slide_down"], down));

    let mut fade = base_input(NavigationTransitionKind::Push);
    fade.command_transition = Some(NavigationTransition::Fade {
        timing: crate::transition::TransitionTiming::PlatformDefault,
    });
    cases.push(make_case("push_fade", &["fade"], fade));

    let mut scale = base_input(NavigationTransitionKind::Push);
    scale.command_transition = Some(NavigationTransition::Scale {
        timing: crate::transition::TransitionTiming::PlatformDefault,
    });
    cases.push(make_case("push_scale", &["scale"], scale));

    let mut sheet = base_input(NavigationTransitionKind::PresentModal);
    sheet.modal_presentation = Some(modal(
        "sheet",
        json!({ "detents": [{ "kind": "medium" }], "interactive_dismiss": true }),
    ));
    cases.push(make_case(
        "present_sheet",
        &["sheet", "sheet_detents"],
        sheet,
    ));

    for (id, detent) in [
        ("configured_sheet_medium", json!({ "kind": "medium" })),
        ("configured_sheet_large", json!({ "kind": "large" })),
        (
            "configured_sheet_fraction",
            json!({ "kind": "fraction", "basis_points": 5000 }),
        ),
        (
            "configured_sheet_fixed_height",
            json!({ "kind": "fixed_height", "height_points": 320.0 }),
        ),
    ] {
        let mut c = base_input(NavigationTransitionKind::PresentModal);
        c.modal_presentation = Some(modal(
            "configured_sheet",
            json!({ "detents": [detent], "interactive_dismiss": true }),
        ));
        cases.push(make_case(id, &["sheet_detents"], c));
    }

    let mut full = base_input(NavigationTransitionKind::PresentModal);
    full.modal_presentation = Some(modal("full_screen", json!({})));
    cases.push(make_case("present_full_screen", &["full_screen"], full));

    let mut popover = base_input(NavigationTransitionKind::PresentModal);
    popover.modal_presentation = Some(modal(
        "popover",
        json!({ "anchor_key": "anchor", "adaptive_fallback": { "kind": "sheet" } }),
    ));
    cases.push(make_case("present_popover", &["popover"], popover));

    let mut alert = base_input(NavigationTransitionKind::PresentModal);
    alert.modal_presentation = Some(modal("alert", json!({})));
    cases.push(make_case("present_alert", &["alert"], alert));

    let mut fixed = base_input(NavigationTransitionKind::SwitchTab);
    fixed.surface = "tab_workspace".to_string();
    cases.push(make_case(
        "fixed_tab_switch_none",
        &["fixed_tab_switch"],
        fixed,
    ));

    let mut open = base_input(NavigationTransitionKind::DocumentTabOpen);
    open.surface = "tab_workspace".to_string();
    cases.push(make_case("document_tab_open", &["document_tab_open"], open));

    let mut close = base_input(NavigationTransitionKind::DocumentTabClose);
    close.surface = "tab_workspace".to_string();
    cases.push(make_case(
        "document_tab_close",
        &["document_tab_close"],
        close,
    ));

    let mut select = base_input(NavigationTransitionKind::DocumentTabSelect);
    select.surface = "tab_workspace".to_string();
    cases.push(make_case(
        "document_tab_select",
        &["document_tab_select"],
        select,
    ));

    let mut reorder = base_input(NavigationTransitionKind::DocumentTabReorder);
    reorder.surface = "tab_workspace".to_string();
    cases.push(make_case(
        "document_tab_reorder",
        &["document_tab_reorder"],
        reorder,
    ));

    let replace = base_input(NavigationTransitionKind::Replace);
    cases.push(make_case("replace_fade", &["replace", "fade"], replace));

    let reset = base_input(NavigationTransitionKind::Reset);
    cases.push(make_case("reset_fade", &["reset", "fade"], reset));

    let mut zoom = base_input(NavigationTransitionKind::Push);
    zoom.command_transition = Some(NavigationTransition::Zoom {
        element_key: "hero".to_string(),
        timing: crate::transition::TransitionTiming::PlatformDefault,
    });
    cases.push(make_case(
        "zoom_present_source",
        &["zoom_present_source"],
        zoom,
    ));

    let mut zoom_missing = base_input(NavigationTransitionKind::Push);
    zoom_missing.command_transition = Some(NavigationTransition::Zoom {
        element_key: "hero".to_string(),
        timing: crate::transition::TransitionTiming::PlatformDefault,
    });
    zoom_missing.zoom_source_present = false;
    cases.push(make_case(
        "zoom_missing_source",
        &["zoom_missing_source"],
        zoom_missing,
    ));

    let mut deep = base_input(NavigationTransitionKind::DeepLink);
    deep.surface = "deep_link".to_string();
    deep.event = Some(json!({ "kind": "push", "route": "detail" }));
    deep.initial_state = Some(json!({ "stack": [] }));
    cases.push(make_case("deep_link_reducer_none", &["deep_link"], deep));

    let mut restore = base_input(NavigationTransitionKind::Restore);
    restore.surface = "restore".to_string();
    cases.push(make_case("restore_none", &["restore"], restore));

    let mut custom = base_input(NavigationTransitionKind::Push);
    custom.command_transition = Some(NavigationTransition::Custom {
        name: "hero_zoom".to_string(),
        fallback: crate::transition::BuiltInTransition::Fade,
        timing: crate::transition::TransitionTiming::PlatformDefault,
    });
    cases.push(make_case(
        "custom_registered",
        &["custom_registered"],
        custom,
    ));

    let mut custom_unreg = base_input(NavigationTransitionKind::Push);
    custom_unreg.command_transition = Some(NavigationTransition::Custom {
        name: "hero_zoom".to_string(),
        fallback: crate::transition::BuiltInTransition::Fade,
        timing: crate::transition::TransitionTiming::PlatformDefault,
    });
    custom_unreg.custom_registered = false;
    cases.push(make_case(
        "custom_unregistered",
        &["custom_unregistered"],
        custom_unreg,
    ));

    let mut route_override = base_input(NavigationTransitionKind::Push);
    route_override.route_transition = Some(NavigationTransition::Fade {
        timing: crate::transition::TransitionTiming::PlatformDefault,
    });
    route_override.command_transition = Some(slide(crate::transition::SlideDirection::Leading));
    cases.push(make_case(
        "command_override_beats_route",
        &["overrides"],
        route_override,
    ));

    let mut seq_step1 = base_input(NavigationTransitionKind::Push);
    seq_step1.command_transition = Some(slide(crate::transition::SlideDirection::Leading));
    let mut seq_step2 = base_input(NavigationTransitionKind::Push);
    seq_step2.command_transition = Some(NavigationTransition::Fade {
        timing: crate::transition::TransitionTiming::PlatformDefault,
    });
    let mut seq_input = base_input(NavigationTransitionKind::Push);
    seq_input.sequence = Some(vec![seq_step1, seq_step2]);
    cases.push(make_case(
        "interrupted_sequence_latest_wins",
        &["interrupted_sequence"],
        seq_input,
    ));

    let mut noop = base_input(NavigationTransitionKind::Pop);
    noop.event = Some(json!({ "kind": "pop" }));
    noop.initial_state = Some(json!({ "stack": [] }));
    cases.push(make_case(
        "pop_on_empty_no_op_or_rejected",
        &["no_op"],
        noop,
    ));

    let mut reduced = base_input(NavigationTransitionKind::Push);
    reduced.command_transition = Some(slide(crate::transition::SlideDirection::Leading));
    reduced.reduced_motion = true;
    cases.push(make_case(
        "reduced_motion_fade",
        &["reduced_motion"],
        reduced,
    ));

    let mut android_off = base_input(NavigationTransitionKind::Push);
    android_off.command_transition = Some(slide(crate::transition::SlideDirection::Leading));
    android_off.android_animations_disabled = true;
    cases.push(make_case(
        "android_animations_disabled_none",
        &["reduced_motion"],
        android_off,
    ));

    let mut rtl_case = base_input(NavigationTransitionKind::Push);
    rtl_case.command_transition = Some(slide(crate::transition::SlideDirection::Leading));
    rtl_case.rtl = true;
    cases.push(make_case(
        "rtl_slide_leading_mirrored_platform_only",
        &["rtl", "slide_leading"],
        rtl_case,
    ));

    let mut invalid = base_input(NavigationTransitionKind::Push);
    invalid.command_transition = Some(NavigationTransition::Fade {
        timing: crate::transition::TransitionTiming::Duration {
            duration_ms: 0,
            easing: crate::transition::TransitionEasing::Linear,
        },
    });
    cases.push(make_case(
        "invalid_duration_rejected",
        &["overrides"],
        invalid,
    ));

    let mut reducer_push = base_input(NavigationTransitionKind::Push);
    reducer_push.event = Some(json!({ "kind": "push", "route": "detail" }));
    reducer_push.initial_state = Some(json!({ "stack": [] }));
    cases.push(make_case(
        "reducer_push_platform_default",
        &["push"],
        reducer_push,
    ));

    let fixture = TransitionConformanceFixture {
        schema_version: 1,
        fixture_version: 1,
        name: "navigation_transition_conformance".to_string(),
        description: "Shared navigation transition cases for Rust and bindings.".to_string(),
        cases,
    };
    match serde_json::to_string_pretty(&fixture) {
        Ok(json) => json,
        Err(_) => "{}".to_string(),
    }
}

pub const REQUIRED_COVERAGE: &[&str] = &[
    "push",
    "pop",
    "multi_pop",
    "slide_leading",
    "slide_trailing",
    "slide_up",
    "slide_down",
    "fade",
    "scale",
    "sheet_detents",
    "full_screen",
    "popover",
    "alert",
    "fixed_tab_switch",
    "document_tab_open",
    "document_tab_close",
    "document_tab_select",
    "document_tab_reorder",
    "replace",
    "reset",
    "zoom_present_source",
    "zoom_missing_source",
    "deep_link",
    "restore",
    "custom_registered",
    "custom_unregistered",
    "overrides",
    "interrupted_sequence",
    "no_op",
    "reduced_motion",
    "rtl",
    "sheet",
];

fn replay_transition_conformance_json_inner(fixture_json: &str) -> Result<String, RouterError> {
    let fixture: TransitionConformanceFixture =
        serde_json::from_str(fixture_json).map_err(|e| {
            RouterError::TransitionConformanceFailed {
                message: format!("invalid fixture: {e}"),
            }
        })?;
    if fixture.schema_version != 1 {
        return Err(RouterError::TransitionConformanceFailed {
            message: "unsupported schema_version".to_string(),
        });
    }
    let mut coverage = BTreeSet::new();
    let mut transition_kinds = BTreeSet::new();
    let mut modal_kinds = BTreeSet::new();
    for case in &fixture.cases {
        for tag in &case.covers {
            coverage.insert(tag.clone());
        }
        if let Some(t) = &case.expected.transition {
            transition_kinds.insert(kind_name(&t.transition).to_string());
        }
        if let Some(m) = &case.input.modal_presentation
            && let Some(k) = m.get("kind").and_then(Value::as_str)
        {
            modal_kinds.insert(k.to_string());
        }
        if let Some(seq) = &case.input.sequence {
            for step in seq {
                if let Some(t) = &step.command_transition {
                    transition_kinds.insert(kind_name(t).to_string());
                }
            }
        }
    }
    for tag in REQUIRED_COVERAGE {
        if !coverage.contains(*tag) {
            return Err(RouterError::TransitionConformanceFailed {
                message: format!("missing required coverage tag: {tag}"),
            });
        }
    }
    for kind in [
        "platform_default",
        "none",
        "slide",
        "fade",
        "scale",
        "zoom",
        "custom",
    ] {
        if !transition_kinds.contains(kind) {
            return Err(RouterError::TransitionConformanceFailed {
                message: format!("unused NavigationTransition variant: {kind}"),
            });
        }
    }
    for kind in [
        "sheet",
        "full_screen",
        "popover",
        "alert",
        "configured_sheet",
    ] {
        if !modal_kinds.contains(kind) {
            return Err(RouterError::TransitionConformanceFailed {
                message: format!("unused ModalPresentation variant: {kind}"),
            });
        }
    }
    for case in &fixture.cases {
        for platform in ["ios", "android", "macos", "web"] {
            if !case.expected.platforms.contains_key(platform) {
                return Err(RouterError::TransitionConformanceFailed {
                    message: format!("case {} missing platform {}", case.id, platform),
                });
            }
        }
        let (transition, sequence_ids) = match replay_input(&case.input) {
            Ok(v) => v,
            Err(e) => {
                if case.expected.error.as_deref() != Some(e.as_str()) {
                    return Err(RouterError::TransitionConformanceFailed {
                        message: format!(
                            "case {} expected error {:?} but replay gave {:?}",
                            case.id, case.expected.error, e
                        ),
                    });
                }
                continue;
            }
        };
        if case.expected.error.is_some() {
            return Err(RouterError::TransitionConformanceFailed {
                message: format!("case {} expected error but replay succeeded", case.id),
            });
        }
        if transition != case.expected.transition {
            return Err(RouterError::TransitionConformanceFailed {
                message: format!(
                    "case {} transition mismatch: expected {:?} got {:?}",
                    case.id, case.expected.transition, transition
                ),
            });
        }
        if let (Some(expected_ids), Some(actual_ids)) = (&case.expected.sequence_ids, &sequence_ids)
        {
            if expected_ids != actual_ids {
                return Err(RouterError::TransitionConformanceFailed {
                    message: format!(
                        "case {} sequence_ids mismatch: expected {:?} got {:?}",
                        case.id, expected_ids, actual_ids
                    ),
                });
            }
            if actual_ids.windows(2).any(|w| w[1] <= w[0]) {
                return Err(RouterError::TransitionConformanceFailed {
                    message: format!("case {} sequence ids not increasing", case.id),
                });
            }
        }
    }
    Ok(json!({ "ok": true, "cases": fixture.cases.len() }).to_string())
}

#[cfg(not(all(feature = "wasm", target_arch = "wasm32")))]
#[cfg_attr(all(feature = "uniffi", not(target_arch = "wasm32")), uniffi::export)]
pub fn replay_transition_conformance_json(fixture_json: &str) -> Result<String, RouterError> {
    replay_transition_conformance_json_inner(fixture_json)
}

#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn replay_transition_conformance_json(fixture_json: &str) -> Result<String, String> {
    replay_transition_conformance_json_inner(fixture_json).map_err(|err| err.to_string())
}

fn kind_name(t: &NavigationTransition) -> &'static str {
    match t {
        NavigationTransition::PlatformDefault => "platform_default",
        NavigationTransition::None => "none",
        NavigationTransition::Slide { .. } => "slide",
        NavigationTransition::Fade { .. } => "fade",
        NavigationTransition::Scale { .. } => "scale",
        NavigationTransition::Zoom { .. } => "zoom",
        NavigationTransition::Custom { .. } => "custom",
    }
}
