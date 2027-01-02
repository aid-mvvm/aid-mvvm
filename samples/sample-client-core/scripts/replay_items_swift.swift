import Foundation

#if canImport(Glibc)
import Glibc
#elseif canImport(Darwin)
import Darwin
#endif

guard CommandLine.arguments.count >= 2 else {
    FileHandle.standardError.write(Data("error: usage: replay_items_swift <fixture-path>\n".utf8))
    exit(2)
}

let fixturePath = CommandLine.arguments[1]

do {
    var fixturePaths: [String] = []
    var isDirectory: ObjCBool = false
    if FileManager.default.fileExists(atPath: fixturePath, isDirectory: &isDirectory), isDirectory.boolValue {
        let entries = try FileManager.default.contentsOfDirectory(atPath: fixturePath)
        fixturePaths = entries
            .filter { $0.hasSuffix(".json") }
            .sorted()
            .map { (fixturePath as NSString).appendingPathComponent($0) }
    } else {
        fixturePaths = [fixturePath]
    }

    for path in fixturePaths {
        let fixtureJSON = try String(contentsOfFile: path, encoding: .utf8)
        _ = try replayItemsFixtureJson(json: fixtureJSON)
    }

    // Direct UniFFI check: deep-link into a nested hierarchy, verify the
    // scheduled effects, answer the first load, and close the app.
    let app = try ItemsApp(config: SampleConfig(apiBaseUrl: "https://example.invalid", environment: "test", maxItems: 20))
    let outcome = try app.dispatch(event: .openDeepLink(url: "aid-sample://collections/col-1/items/item-1/details/det-1"))
    guard outcome.effectSchedules.count == 4 else {
        throw NSError(domain: "replay_items_swift", code: 1, userInfo: [
            NSLocalizedDescriptionKey: "expected 4 effect schedules, got \(outcome.effectSchedules.count)"
        ])
    }

    var firstLoad: (effectId: EffectId, request: ApiRequest)?
    for effect in outcome.effects {
        if case let .loadScreen(effectId, _, _, request, _) = effect {
            firstLoad = (effectId, request)
            break
        }
    }
    guard let firstLoad else {
        throw NSError(domain: "replay_items_swift", code: 1, userInfo: [
            NSLocalizedDescriptionKey: "no ItemsEffect.loadScreen found in dispatch outcome"
        ])
    }

    let response = bundledHierarchyResponse(request: firstLoad.request)
    _ = try app.submitApiResponse(effectId: firstLoad.effectId, response: response)
    _ = app.close()

    print("ok: replayed \(fixturePaths.count) items fixture(s) via Swift UniFFI")
} catch {
    FileHandle.standardError.write(Data("error: items replay failed: \(error)\n".utf8))
    exit(1)
}
