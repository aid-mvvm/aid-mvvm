#!/usr/bin/env python3
"""Replay a conformance sequence through generated Python UniFFI bindings."""

import argparse
import enum
import json
import re
import sys


def to_snake_case(name):
    s1 = re.sub(r"(.)([A-Z][a-z]+)", r"\1_\2", name)
    return re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", s1).lower()


def convert(value):
    """Convert a Python binding value to the serde JSON shape."""
    if value is None or isinstance(value, (bool, int, float, str)):
        return value
    if isinstance(value, (bytes, bytearray)):
        return list(value)
    if isinstance(value, (list, tuple)):
        return [convert(item) for item in value]
    if isinstance(value, dict):
        return {key: convert(item) for key, item in value.items()}
    if isinstance(value, enum.Enum):
        return {"kind": to_snake_case(value.name)}
    cls_name = type(value).__name__
    if cls_name.startswith("UniffiEnumVariant"):
        bases = type(value).__bases__
        base_name = bases[0].__name__ if bases else ""
        prefix = "UniffiEnumVariant" + base_name
        variant = cls_name[len(prefix):] if cls_name.startswith(prefix) else cls_name[len("UniffiEnumVariant"):]
        result = {"kind": to_snake_case(variant)}
        for key, item in vars(value).items():
            result[key] = convert(item)
        return result
    if isinstance(value, BaseException):
        result = {"kind": to_snake_case(cls_name)}
        for key, item in vars(value).items():
            if key == "args":
                continue
            result[key] = convert(item)
        return result
    if hasattr(value, "__dict__"):
        return {key: convert(item) for key, item in vars(value).items()}
    return value


def build_route(modules, data):
    sample_client_core = modules["sample_client_core"]
    kind = data.get("kind") if isinstance(data, dict) else None
    if kind == "home":
        return sample_client_core.SampleRoute.HOME()
    if kind == "settings":
        return sample_client_core.SampleRoute.SETTINGS()
    if kind == "help_modal":
        return sample_client_core.SampleRoute.HELP_MODAL()
    if kind == "item_detail":
        return sample_client_core.SampleRoute.ITEM_DETAIL(item_id=data["item_id"])
    raise ValueError(f"unknown route kind: {kind!r}")


def build_sheet_detent(modules, data):
    router = modules["aid_mvvm_router"]
    kind = data.get("kind") if isinstance(data, dict) else None
    if kind == "medium":
        variant = router.SheetDetent.MEDIUM
        return variant() if callable(variant) else variant
    if kind == "large":
        variant = router.SheetDetent.LARGE
        return variant() if callable(variant) else variant
    if kind == "fraction":
        return router.SheetDetent.FRACTION(basis_points=data["basis_points"])
    if kind == "fixed_height":
        return router.SheetDetent.FIXED_HEIGHT(points=data["points"])
    raise ValueError(f"unknown sheet detent kind: {kind!r}")


def build_popover_fallback(modules, data):
    router = modules["aid_mvvm_router"]
    kind = data.get("kind") if isinstance(data, dict) else None
    mapping = {
        "sheet": "SHEET",
        "full_screen": "FULL_SCREEN",
        "alert": "ALERT",
    }
    if kind not in mapping:
        raise ValueError(f"unknown popover fallback kind: {kind!r}")
    variant = getattr(router.PopoverFallback, mapping[kind])
    return variant() if callable(variant) else variant


def build_presentation(modules, data):
    router = modules["aid_mvvm_router"]
    kind = data.get("kind") if isinstance(data, dict) else None
    if kind == "sheet":
        return router.ModalPresentation.SHEET()
    if kind == "full_screen":
        return router.ModalPresentation.FULL_SCREEN()
    if kind == "alert":
        return router.ModalPresentation.ALERT()
    if kind == "configured_sheet":
        return router.ModalPresentation.CONFIGURED_SHEET(
            detents=[build_sheet_detent(modules, detent) for detent in data.get("detents", [])],
            interactive_dismiss=data["interactive_dismiss"],
        )
    if kind == "popover":
        return router.ModalPresentation.POPOVER(
            anchor_key=data["anchor_key"],
            adaptive_fallback=build_popover_fallback(
                modules, data.get("adaptive_fallback", {"kind": "sheet"})
            ),
        )
    raise ValueError(f"unknown modal presentation kind: {kind!r}")


def build_navigation_action(modules, data):
    sample_client_core = modules["sample_client_core"]
    kind = data.get("kind") if isinstance(data, dict) else None
    if kind == "push":
        return sample_client_core.AppNavigationAction.PUSH(route=build_route(modules, data["route"]))
    if kind == "pop":
        return sample_client_core.AppNavigationAction.POP()
    if kind == "back":
        return sample_client_core.AppNavigationAction.BACK()
    if kind == "pop_to_root":
        return sample_client_core.AppNavigationAction.POP_TO_ROOT()
    if kind == "present_modal":
        return sample_client_core.AppNavigationAction.PRESENT_MODAL(
            route=build_route(modules, data["route"]),
            presentation=build_presentation(modules, data["presentation"]),
        )
    if kind == "dismiss_modal":
        return sample_client_core.AppNavigationAction.DISMISS_MODAL()
    if kind == "reset":
        return sample_client_core.AppNavigationAction.RESET(root=build_route(modules, data["root"]))
    raise ValueError(f"unknown navigation action kind: {kind!r}")


def build_event(modules, data):
    sample_client_core = modules["sample_client_core"]
    kind = data.get("kind") if isinstance(data, dict) else None
    if kind == "load_items":
        return sample_client_core.SampleEvent.LOAD_ITEMS()
    if kind == "items_loaded":
        return sample_client_core.SampleEvent.ITEMS_LOADED(
            items=[sample_client_core.CatalogItem(**item) for item in data["items"]]
        )
    if kind == "select_item":
        return sample_client_core.SampleEvent.SELECT_ITEM(item_id=data["item_id"])
    if kind == "navigate":
        return sample_client_core.SampleEvent.NAVIGATE(action=build_navigation_action(modules, data["action"]))
    if kind == "open_deep_link":
        return sample_client_core.SampleEvent.OPEN_DEEP_LINK(url=data["url"])
    if kind == "fail_with":
        return sample_client_core.SampleEvent.FAIL_WITH(message=data["message"])
    raise ValueError(f"unknown event kind: {kind!r}")


def build_effect_id(modules, value):
    if isinstance(value, dict):
        value = value["value"]
    return modules["aid_mvvm_core"].EffectId(value=value)


def build_api_response(modules, data):
    core = modules["aid_mvvm_core"]
    headers = [
        core.Header(name=header["name"], value=header["value"]) for header in data.get("headers", [])
    ]
    return core.ApiResponse(
        effect_id=build_effect_id(modules, data["effect_id"]),
        status=data["status"],
        headers=headers,
        body=bytes(data.get("body", [])),
    )


def outcome_to_json(outcome):
    result = {
        "state": convert(outcome.snapshot.state),
        "effects": convert(outcome.effects),
    }
    if outcome.cancelled_effects:
        result["cancelled_effects"] = convert(outcome.cancelled_effects)
    result["navigation"] = convert(outcome.snapshot.state.navigation)
    result["ignored"] = outcome.ignored
    result["queued"] = outcome.queued
    return result


def error_to_json(app, error):
    snapshot = app.snapshot()
    return {
        "state": convert(snapshot.state),
        "effects": [],
        "navigation": convert(snapshot.state.navigation),
        "ignored": False,
        "queued": False,
        "error": {"kind": "reducer", "error": convert(error)},
    }


def execute_step(app, modules, input_data):
    sample_client_core = modules["sample_client_core"]
    kind = input_data.get("kind") if isinstance(input_data, dict) else None
    try:
        if kind == "event":
            return outcome_to_json(app.dispatch(build_event(modules, input_data["event"])))
        if kind == "effect_result":
            return outcome_to_json(
                app.submit_effect_result(
                    build_effect_id(modules, input_data["effect_id"]),
                    build_event(modules, input_data["event"]),
                )
            )
        if kind == "api_response":
            return outcome_to_json(
                app.submit_api_response(
                    build_effect_id(modules, input_data["effect_id"]),
                    build_api_response(modules, input_data["response"]),
                )
            )
        if kind == "close_screen":
            cancelled = app.close()
            snapshot = app.snapshot()
            result = {
                "state": convert(snapshot.state),
                "effects": [],
            }
            if cancelled:
                result["cancelled_effects"] = convert(cancelled)
            result["navigation"] = convert(snapshot.state.navigation)
            result["ignored"] = False
            result["queued"] = False
            return result
        raise ValueError(f"unknown conformance input kind: {kind!r}")
    except sample_client_core.SampleError as error:
        return error_to_json(app, error)


def main(argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("--bindings-dir", required=True)
    parser.add_argument("sequence")
    parser.add_argument("--out", default=None)
    args = parser.parse_args(argv)

    try:
        sys.path.insert(0, args.bindings_dir)
        from python import aid_mvvm_core
        from python import aid_mvvm_router
        from python import sample_client_core

        modules = {
            "sample_client_core": sample_client_core,
            "aid_mvvm_core": aid_mvvm_core,
            "aid_mvvm_router": aid_mvvm_router,
        }

        with open(args.sequence, encoding="utf-8") as handle:
            sequence = json.load(handle)

        if sequence.get("schema_version") != 1:
            raise ValueError(
                f"unsupported schema_version: {sequence.get('schema_version')!r} (expected 1)"
            )

        config_data = sequence["config"]
        app = sample_client_core.SampleApp(
            sample_client_core.SampleConfig(
                api_base_url=config_data["api_base_url"],
                environment=config_data["environment"],
                max_items=config_data["max_items"],
            )
        )

        snapshot = app.snapshot()
        if convert(snapshot.state) != sequence["initial_state"]:
            raise ValueError(
                f"initial state mismatch: constructed state differs from initial_state in sequence '{sequence.get('name')}'"
            )
        if convert(app.navigation_state()) != sequence["initial_navigation"]:
            raise ValueError(
                f"initial navigation mismatch: constructed navigation differs from initial_navigation in sequence '{sequence.get('name')}'"
            )

        recorded_steps = []
        for step in sequence["steps"]:
            step_object = {}
            if "label" in step and step["label"] is not None:
                step_object["label"] = step["label"]
            step_object["input"] = step["input"]
            step_object["expected"] = execute_step(app, modules, step["input"])
            recorded_steps.append(step_object)

        output = {
            "schema_version": sequence["schema_version"],
            "name": sequence["name"],
        }
        if "description" in sequence and sequence["description"] is not None:
            output["description"] = sequence["description"]
        output["config"] = sequence["config"]
        output["initial_state"] = sequence["initial_state"]
        output["initial_navigation"] = sequence["initial_navigation"]
        output["steps"] = recorded_steps

        rendered = json.dumps(output, indent=2) + "\n"
        if args.out:
            with open(args.out, "w", encoding="utf-8") as handle:
                handle.write(rendered)
        else:
            sys.stdout.write(rendered)
    except Exception as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
