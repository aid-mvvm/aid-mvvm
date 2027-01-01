# Demo tour

The demo tour is one deterministic, versioned tour shared by iOS, Android, macOS, and web platform repositories. It gives every platform the same sequence of user actions, bundled API responses, expected states, and screenshot checkpoints, so the same behavior can be demonstrated and checked in each platform repository.

The committed fixture is `samples/sample-client-core/fixtures/demo/demo_tour.json`. It uses `schema_version: 1` and `tour_version: 1`. Platform repositories should copy it from an exact pinned framework commit and check both version fields before replaying it.

## Tour format

The tour uses the existing golden JSON format, extended with `tour_version`, `scenes`, and `media_manifest`. The `steps` array is one continuous sequence. Each step contains a `label`, an `input`, and an `expected` outcome with state, effects, cancelled effects, navigation, ignored flag, and errors where applicable. A scene contains the events and bundled API responses for its step range.

Scenes are contiguous ranges `[start_step, end_step)` of that one sequence: the first scene starts at step `0`, each following scene starts where the previous scene ended, and the last scene ends at the end of `steps`. A scene contains:

- `id`: lowercase kebab-case identifier.
- `title` and `explanation`: short human-readable description.
- `start_step` and `end_step`: the half-open step range.
- `platforms`: the platforms the scene applies to.
- `omitted_platforms`: an object mapping each non-applicable platform to a reason.
- `accessibility_ids`: an object mapping control names to identifiers starting with `demo.`.
- `checkpoints`: an array of `{ "id", "step", "caption" }` entries, each pointing at a step inside the scene range.

For `api_response` inputs, the response `body` is an array of UTF-8 bytes; decode it if needed. Serve these bundled responses during replay and never make live network calls.

Desktop scenes currently apply to macOS only. The other platforms are listed in `omitted_platforms` with reasons, because they show the common navigation flow rather than desktop document tabs.

## Scenes

The tour contains these scenes, in order:

1. **Loading the guide** (`loading`)
2. **List and detail** (`list-and-detail`)
3. **Back navigation** (`back-navigation`)
4. **Modal sheet** (`modal`)
5. **Deep links** (`deep-link`)
6. **Empty state** (`empty-state`)
7. **Error and retry** (`error-retry`)
8. **Stale results** (`stale-results`)
9. **Desktop tabs** (`desktop-tabs`)
10. **Desktop deep link** (`desktop-deep-link`)
11. **Queued dispatch** (`desktop-queued-dispatch`)
12. **Save and restore tabs** (`desktop-save-restore`)
13. **Closing a pending tab** (`desktop-close-tab`)

The first eight scenes are common scenes. The remaining scenes are desktop scenes.

## New inputs

In addition to the inputs described in [conformance-fixtures.md](conformance-fixtures.md), the tour uses:

- `save_tabs`: records the saved tab workspace in `expected.saved_tabs`.
- `restore_saved_tabs`: restores the most recent saved string.
- `dispatch_with_observer`: dispatches `queued_event` once from the first observer notification and records `expected.observer_queued`.

## Bindings

The generated bindings expose tab persistence on `ItemsApp`:

- UniFFI: `save_tabs()` and `restore_tabs(json)`.
- WASM: `saveTabs()` and `restoreTabs(json)`, plus `dispatchWithObserver` for the queued-dispatch input.

Saved JSON contains no outstanding effects. Restore requires the pinned home tab first and rejects invalid data. Closing tabs or restoring cancels pending detail loads; native platforms must cancel the `cancelled_effects` returned to them.

Mobile back behavior: Back pops within a stack or dismisses/pops modal navigation. On a detail tab root, Back fails with `cannot_pop_root`, so return to the list by selecting the home tab.

## Consuming in platform repositories

1. Copy `samples/sample-client-core/fixtures/demo/demo_tour.json` from an exact pinned framework commit.
2. Check `schema_version` is `1` and `tour_version` is `1`.
3. Create a fresh `ItemsApp`.
4. Replay steps from the beginning, in order, because later scenes depend on earlier state. Do not skip earlier steps of the sequence.
5. Common scenes are a prefix, so platforms without desktop scenes can stop before the first desktop scene (`desktop-tabs`).
6. Serve bundled `api_response` bodies and never make live network calls. Cancel returned `cancelled_effects`.
7. Compare each expected outcome: state, effects, cancelled effects, navigation, ignored flag, queued flag when present, and error.
8. Apply the scene `accessibility_ids` to the corresponding controls.
9. Capture each checkpoint in light and dark appearance after its step.
10. To open a particular scene, replay the prefix quietly, without capturing, up to that scene.

## Updating and verifying

Regenerate the fixture only with the explicit update command:

```sh
scripts/update-goldens.sh demo
```

Never edit the fixture by hand.

Verify with:

```sh
cargo test --manifest-path samples/sample-client-core/Cargo.toml --locked --test demo_tour_replay --test demo_tour_drift
cargo run --manifest-path samples/sample-client-core/Cargo.toml --bin replay_items_fixtures --locked -- samples/sample-client-core/fixtures/demo
```

`scripts/verify.sh` also runs native and WASM replay. Existing fixtures remain separate under `fixtures/items`.

## Media manifest

Captured media manifests belong outside `fixtures/demo`. Do not commit screenshot or video binaries to git. Platform repositories can publish reviewed media as public GitHub Release assets and record optional `https` `url` fields in the manifest.

A manifest must contain exactly the fields named by the tour's `media_manifest.required_fields`: `manifest_version`, `tour_version`, `framework_commit`, `capturing_repository_commit`, `screenshots`, and `videos`. `framework_commit` is the framework revision used; `capturing_repository_commit` is the platform repository revision captured. `manifest_version` and `tour_version` must be `1`, and both commits must be 40 lowercase hex characters.

The tour's `media_manifest` contract requires themes `["light", "dark"]`, screenshot extension `.png`, screenshot filename pattern `{platform}-{scene_id}-{checkpoint_id}-{theme}.png`, video filename pattern `{platform}-demo-tour.mp4`, video durations between 20 and 40 seconds, and the required fields above.

Each screenshot entry has `platform`, `scene_id`, `checkpoint_id`, and `light` and `dark` assets. Each asset has `theme`, `filename`, `alt_text`, positive integer `width` and `height`, a 64-character lowercase hex `sha256`, and an optional `url`. Each video has `platform`, `theme`, `filename`, `caption`, positive integer `width` and `height`, a finite `duration_seconds` within the contract bounds, a `sha256`, and an optional `url`. Filenames must match the contract patterns, themes must be `light` or `dark`, and filenames must be unique.

Validation also checks that every screenshot entry belongs to a scene and checkpoint in the tour and applies to its platform, that each platform present has exactly one screenshot for every checkpoint of every applicable scene and exactly one video, and that optional `url` values are valid `https` URLs. With `--media-dir`, each listed file must exist inside the media directory and its SHA-256 must match the manifest.

The following example shows one screenshot pair and one video. An actual manifest must include every checkpoint for every platform present, not just one pair:

```json
{
  "manifest_version": 1,
  "tour_version": 1,
  "framework_commit": "0000000000000000000000000000000000000000",
  "capturing_repository_commit": "1111111111111111111111111111111111111111",
  "screenshots": [
    {
      "platform": "ios",
      "scene_id": "loading",
      "checkpoint_id": "loading",
      "light": {
        "theme": "light",
        "filename": "ios-loading-loading-light.png",
        "alt_text": "Loading the travel guide list.",
        "width": 1170,
        "height": 2532,
        "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
      },
      "dark": {
        "theme": "dark",
        "filename": "ios-loading-loading-dark.png",
        "alt_text": "Loading the travel guide list.",
        "width": 1170,
        "height": 2532,
        "sha256": "1111111111111111111111111111111111111111111111111111111111111111"
      }
    }
  ],
  "videos": [
    {
      "platform": "ios",
      "theme": "light",
      "filename": "ios-demo-tour.mp4",
      "caption": "Demo tour on iOS.",
      "width": 1170,
      "height": 2532,
      "duration_seconds": 30,
      "sha256": "2222222222222222222222222222222222222222222222222222222222222222"
    }
  ]
}
```

Validate a manifest with:

```sh
python3 samples/sample-client-core/scripts/validate_demo_media.py path/to/manifest.json --media-dir path/to/media
PYTHONDONTWRITEBYTECODE=1 python3 samples/sample-client-core/tests/demo_media_manifest_test.py
```
