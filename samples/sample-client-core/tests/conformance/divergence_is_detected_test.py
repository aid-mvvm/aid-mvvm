import copy
import importlib.util
import json
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

_CRATE_DIR = Path(__file__).resolve().parents[2]
_GOLDEN = _CRATE_DIR / "fixtures" / "conformance" / "load_select_navigate_sequence.json"
_COMPARATOR = _CRATE_DIR / "scripts" / "compare_conformance.py"


def _load_comparator():
    spec = importlib.util.spec_from_file_location("compare_conformance", _COMPARATOR)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def _mutate_first_leaf(value):
    if isinstance(value, dict):
        for key in value:
            if _mutate_first_leaf(value[key]):
                return True
        return False
    if isinstance(value, list) and value:
        return _mutate_first_leaf(value[0])
    return False


def _find_and_mutate(obj, key):
    if isinstance(obj, dict):
        if key in obj:
            obj[key] = _changed(obj[key])
            return True
        return any(_find_and_mutate(value, key) for value in obj.values())
    if isinstance(obj, list):
        return any(_find_and_mutate(item, key) for item in obj)
    return False


def _changed(value):
    if isinstance(value, bool):
        return not value
    if isinstance(value, (int, float)):
        return value + 1
    if isinstance(value, str):
        return value + "_changed"
    if value is None:
        return "changed"
    return value


class DivergenceIsDetectedTest(unittest.TestCase):
    def setUp(self):
        self.comparator = _load_comparator()
        with open(_GOLDEN, encoding="utf-8") as handle:
            self.golden = json.load(handle)

    def _write_mutated(self, directory, mutate):
        data = copy.deepcopy(self.golden)
        mutate(data)
        path = Path(directory) / "recorded.json"
        with open(path, "w", encoding="utf-8") as handle:
            json.dump(data, handle, indent=2)
        return path

    def test_identical_recordings_match(self):
        self.assertEqual(self.comparator.compare(str(_GOLDEN), [str(_GOLDEN)]), [])
        self.assertEqual(self.comparator.main([str(_GOLDEN), str(_GOLDEN)]), 0)

    def test_changed_state_is_detected(self):
        def mutate(data):
            for step in data["steps"]:
                state = step.get("expected", {}).get("state")
                if isinstance(state, dict) and "loading" in state:
                    state["loading"] = not state["loading"]
                    return
            # Fallback: change the first leaf of the first expected state.
            _mutate_first_leaf(data["steps"][0]["expected"]["state"])

        with TemporaryDirectory() as directory:
            recorded = self._write_mutated(directory, mutate)
            differences = self.comparator.compare(str(_GOLDEN), [str(recorded)])
            self.assertTrue(differences)
            self.assertTrue(any("state" in difference for difference in differences), differences)
            self.assertEqual(self.comparator.main([str(_GOLDEN), str(recorded)]), 1)

    def test_changed_effect_is_detected(self):
        def mutate(data):
            for step in data["steps"]:
                effects = step.get("expected", {}).get("effects")
                if isinstance(effects, list) and effects:
                    effects.pop(0)
                    return
            raise AssertionError("golden fixture has no non-empty effects to mutate")

        with TemporaryDirectory() as directory:
            recorded = self._write_mutated(directory, mutate)
            differences = self.comparator.compare(str(_GOLDEN), [str(recorded)])
            self.assertTrue(differences)
            self.assertTrue(any("effects" in difference for difference in differences), differences)
            self.assertEqual(self.comparator.main([str(_GOLDEN), str(recorded)]), 1)

    def test_changed_navigation_is_detected(self):
        def mutate(data):
            for step in data["steps"]:
                expected = step.get("expected", {})
                if not isinstance(expected, dict):
                    continue
                navigation = expected.get("navigation")
                if not isinstance(navigation, dict):
                    continue
                current_route = navigation.get("current_route")
                if not isinstance(current_route, dict):
                    continue
                replacement = (
                    {"kind": "home"}
                    if current_route.get("kind") == "settings"
                    else {"kind": "settings"}
                )
                navigation["current_route"] = replacement
                state = expected.get("state")
                if isinstance(state, dict):
                    state_navigation = state.get("navigation")
                    if isinstance(state_navigation, dict) and isinstance(
                        state_navigation.get("current_route"), dict
                    ):
                        state_navigation["current_route"] = dict(replacement)
                return
            raise AssertionError("golden fixture has no current_route to mutate")

        with TemporaryDirectory() as directory:
            recorded = self._write_mutated(directory, mutate)
            differences = self.comparator.compare(str(_GOLDEN), [str(recorded)])
            self.assertTrue(differences)
            self.assertTrue(any("navigation" in difference for difference in differences), differences)
            self.assertEqual(self.comparator.main([str(_GOLDEN), str(recorded)]), 1)


if __name__ == "__main__":
    unittest.main()
