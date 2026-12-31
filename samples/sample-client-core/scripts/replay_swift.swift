import Foundation

struct ReplayError: Error, CustomStringConvertible {
    let message: String
    var description: String { message }
}

func fail(_ message: String) -> ReplayError {
    ReplayError(message: message)
}

func jsonDict(_ value: Any?) throws -> [String: Any] {
    guard let dict = value as? [String: Any] else {
        throw fail("expected JSON object")
    }
    return dict
}

func jsonString(_ value: Any?) throws -> String {
    guard let string = value as? String else {
        throw fail("expected JSON string")
    }
    return string
}

func jsonBool(_ value: Any?) throws -> Bool {
    if let number = value as? NSNumber {
        return number.boolValue
    }
    throw fail("expected JSON boolean")
}

func jsonNumber(_ value: Any?) throws -> NSNumber {
    guard let number = value as? NSNumber else {
        throw fail("expected JSON number")
    }
    return number
}

func jsonArray(_ value: Any?) throws -> [Any] {
    guard let array = value as? [Any] else {
        throw fail("expected JSON array")
    }
    return array
}

func effectId(from value: Any?) throws -> EffectId {
    if let dict = value as? [String: Any] {
        return EffectId(value: try jsonString(dict["value"]))
    }
    return EffectId(value: try jsonString(value))
}

func buildRoute(_ data: [String: Any]) throws -> SampleRoute {
    switch try jsonString(data["kind"]) {
    case "home":
        return .home
    case "item_detail":
        return .itemDetail(itemId: try jsonString(data["item_id"]))
    case "settings":
        return .settings
    case "help_modal":
        return .helpModal
    case let kind:
        throw fail("unknown route kind: \(kind)")
    }
}

func buildPresentation(_ data: [String: Any]) throws -> ModalPresentation {
    switch try jsonString(data["kind"]) {
    case "sheet":
        return .sheet
    case "full_screen":
        return .fullScreen
    case let kind:
        throw fail("unknown modal presentation kind: \(kind)")
    }
}

func buildNavigationAction(_ data: [String: Any]) throws -> AppNavigationAction {
    switch try jsonString(data["kind"]) {
    case "push":
        return .push(route: try buildRoute(jsonDict(data["route"])))
    case "pop":
        return .pop
    case "back":
        return .back
    case "pop_to_root":
        return .popToRoot
    case "present_modal":
        return .presentModal(
            route: try buildRoute(jsonDict(data["route"])),
            presentation: try buildPresentation(jsonDict(data["presentation"]))
        )
    case "dismiss_modal":
        return .dismissModal
    case "reset":
        return .reset(root: try buildRoute(jsonDict(data["root"])))
    case let kind:
        throw fail("unknown navigation action kind: \(kind)")
    }
}

func buildEvent(_ data: [String: Any]) throws -> SampleEvent {
    switch try jsonString(data["kind"]) {
    case "load_items":
        return .loadItems
    case "items_loaded":
        let items = try jsonArray(data["items"]).map { item -> CatalogItem in
            let dict = try jsonDict(item)
            return CatalogItem(
                id: try jsonString(dict["id"]),
                title: try jsonString(dict["title"]),
                completed: try jsonBool(dict["completed"])
            )
        }
        return .itemsLoaded(items: items)
    case "select_item":
        return .selectItem(itemId: try jsonString(data["item_id"]))
    case "navigate":
        return .navigate(action: try buildNavigationAction(jsonDict(data["action"])))
    case "open_deep_link":
        return .openDeepLink(url: try jsonString(data["url"]))
    case "fail_with":
        return .failWith(message: try jsonString(data["message"]))
    case let kind:
        throw fail("unknown event kind: \(kind)")
    }
}

func buildApiResponse(_ data: [String: Any]) throws -> ApiResponse {
    let headers = try (data["headers"] as? [Any] ?? []).map { header -> Header in
        let dict = try jsonDict(header)
        return Header(name: try jsonString(dict["name"]), value: try jsonString(dict["value"]))
    }
    var body = Data()
    if let rawBody = data["body"] {
        let bytes = try jsonArray(rawBody).map { item -> UInt8 in
            UInt8(truncatingIfNeeded: (item as? NSNumber)?.intValue ?? 0)
        }
        body = Data(bytes)
    }
    return ApiResponse(
        effectId: try effectId(from: data["effect_id"]),
        status: try jsonNumber(data["status"]).uint16Value,
        headers: headers,
        body: body
    )
}

func convertRoute(_ route: SampleRoute) -> Any {
    switch route {
    case .home:
        return ["kind": "home"]
    case .itemDetail(let itemId):
        return ["kind": "item_detail", "item_id": itemId]
    case .settings:
        return ["kind": "settings"]
    case .helpModal:
        return ["kind": "help_modal"]
    }
}

func convertPresentation(_ presentation: ModalPresentation) -> Any {
    switch presentation {
    case .sheet:
        return ["kind": "sheet"]
    case .fullScreen:
        return ["kind": "full_screen"]
    }
}

func convertNavigation(_ navigation: AppNavigationState) -> Any {
    var result: [String: Any] = [:]
    if let activeTab = navigation.activeTab {
        result["active_tab"] = ["value": activeTab.value]
    } else {
        result["active_tab"] = NSNull()
    }
    result["active_stack"] = navigation.activeStack.map(convertRoute)
    result["modals"] = navigation.modals.map { modal -> [String: Any] in
        [
            "stack": modal.stack.map(convertRoute),
            "presentation": convertPresentation(modal.presentation),
        ]
    }
    result["current_route"] = convertRoute(navigation.currentRoute)
    result["serialized_current"] = [
        "path": navigation.serializedCurrent.path,
        "params": navigation.serializedCurrent.params.map { param -> [String: Any] in
            ["key": param.key, "value": param.value]
        },
    ]
    return result
}

func convertItem(_ item: CatalogItem) -> Any {
    ["id": item.id, "title": item.title, "completed": item.completed]
}

func convertState(_ state: SampleState) -> Any {
    [
        "environment": state.environment,
        "items": state.items.map(convertItem),
        "selected_item_id": state.selectedItemId as Any? ?? NSNull(),
        "loading": state.loading,
        "last_error": state.lastError as Any? ?? NSNull(),
        "navigation": convertNavigation(state.navigation),
    ]
}

func convertMethod(_ method: ApiMethod) -> Any {
    switch method {
    case .get:
        return ["kind": "get"]
    case .post:
        return ["kind": "post"]
    case .put:
        return ["kind": "put"]
    case .patch:
        return ["kind": "patch"]
    case .delete:
        return ["kind": "delete"]
    }
}

func convertRequest(_ request: ApiRequest) -> Any {
    [
        "effect_id": ["value": request.effectId.value],
        "method": convertMethod(request.method),
        "path": request.path,
        "headers": request.headers.map { header -> [String: Any] in
            ["name": header.name, "value": header.value]
        },
        "body": request.body.map { data -> Any in data.map { NSNumber(value: $0) } } ?? NSNull(),
    ]
}

func convertEffect(_ effect: SampleEffect) -> Any {
    switch effect {
    case .fetchItems(let effectId, let request):
        return [
            "kind": "fetch_items",
            "effect_id": ["value": effectId.value],
            "request": convertRequest(request),
        ]
    case .trackSelection(let effectId, let itemId):
        return [
            "kind": "track_selection",
            "effect_id": ["value": effectId.value],
            "item_id": itemId,
        ]
    }
}

func convertCancelEffect(_ effect: CancelEffect) -> Any {
    ["effect_id": ["value": effect.effectId.value]]
}

func convertCoreError(_ error: CoreError) -> Any {
    switch error {
    case .EmptyEffectId:
        return ["kind": "empty_effect_id"]
    case .DuplicateEffectId(let effectId):
        return ["kind": "duplicate_effect_id", "effect_id": effectId]
    case .InvalidApiRequest(let message):
        return ["kind": "invalid_api_request", "message": message]
    case .ResponseParseFailed(let message):
        return ["kind": "response_parse_failed", "message": message]
    case .ScreenClosed:
        return ["kind": "screen_closed"]
    }
}

func convertRouterError(_ error: RouterError) -> Any {
    switch error {
    case .EmptyStack:
        return ["kind": "empty_stack"]
    case .EmptyTabId:
        return ["kind": "empty_tab_id"]
    case .DuplicateTabId(let tabId):
        return ["kind": "duplicate_tab_id", "tab_id": tabId]
    case .EmptyTabs:
        return ["kind": "empty_tabs"]
    case .TabsNotConfigured:
        return ["kind": "tabs_not_configured"]
    case .UnknownTab(let tabId):
        return ["kind": "unknown_tab", "tab_id": tabId]
    case .CannotPopRoot:
        return ["kind": "cannot_pop_root"]
    case .InvalidDepth(let depth, let currentDepth):
        return ["kind": "invalid_depth", "depth": depth, "current_depth": currentDepth]
    case .NoModalToDismiss:
        return ["kind": "no_modal_to_dismiss"]
    case .InvalidRoutePath(let path):
        return ["kind": "invalid_route_path", "path": path]
    case .EmptyRouteParamKey:
        return ["kind": "empty_route_param_key"]
    case .RouteDeserializationFailed(let message):
        return ["kind": "route_deserialization_failed", "message": message]
    case .UnknownRoute(let path):
        return ["kind": "unknown_route", "path": path]
    }
}

func convertDeepLinkError(_ error: DeepLinkError) -> Any {
    switch error {
    case .Malformed(let link, let message):
        return ["kind": "malformed", "link": link, "message": message]
    case .Unknown(let path):
        return ["kind": "unknown", "path": path]
    }
}

func convertSampleError(_ error: SampleError) -> Any {
    switch error {
    case .InvalidConfig(let message):
        return ["kind": "invalid_config", "message": message]
    case .EmptyItemId:
        return ["kind": "empty_item_id"]
    case .ItemNotFound(let itemId):
        return ["kind": "item_not_found", "item_id": itemId]
    case .Domain(let message):
        return ["kind": "domain", "message": message]
    case .Core(let source):
        return ["kind": "core", "source": convertCoreError(source)]
    case .Router(let source):
        return ["kind": "router", "source": convertRouterError(source)]
    case .DeepLink(let source):
        return ["kind": "deep_link", "source": convertDeepLinkError(source)]
    }
}

func outcomeToJSON(_ outcome: AppDispatchOutcome) -> Any {
    var result: [String: Any] = [
        "state": convertState(outcome.snapshot.state),
        "effects": outcome.effects.map(convertEffect),
    ]
    if !outcome.cancelledEffects.isEmpty {
        result["cancelled_effects"] = outcome.cancelledEffects.map(convertCancelEffect)
    }
    result["navigation"] = convertNavigation(outcome.snapshot.state.navigation)
    result["ignored"] = outcome.ignored
    result["queued"] = outcome.queued
    return result
}

func errorToJSON(app: SampleApp, error: SampleError) -> Any {
    let snapshot = app.snapshot()
    return [
        "state": convertState(snapshot.state),
        "effects": [],
        "navigation": convertNavigation(snapshot.state.navigation),
        "ignored": false,
        "queued": false,
        "error": ["kind": "reducer", "error": convertSampleError(error)],
    ]
}

func executeStep(app: SampleApp, input: [String: Any]) throws -> Any {
    guard let kind = input["kind"] as? String else {
        throw fail("unknown conformance input kind: nil")
    }
    switch kind {
    case "event":
        let event = try buildEvent(jsonDict(input["event"]))
        do {
            return outcomeToJSON(try app.dispatch(event: event))
        } catch let error as SampleError {
            return errorToJSON(app: app, error: error)
        }
    case "effect_result":
        let id = try effectId(from: input["effect_id"])
        let event = try buildEvent(jsonDict(input["event"]))
        do {
            return outcomeToJSON(try app.submitEffectResult(effectId: id, event: event))
        } catch let error as SampleError {
            return errorToJSON(app: app, error: error)
        }
    case "api_response":
        let id = try effectId(from: input["effect_id"])
        let response = try buildApiResponse(jsonDict(input["response"]))
        do {
            return outcomeToJSON(try app.submitApiResponse(effectId: id, response: response))
        } catch let error as SampleError {
            return errorToJSON(app: app, error: error)
        }
    case "close_screen":
        let cancelled = app.close()
        let snapshot = app.snapshot()
        var result: [String: Any] = [
            "state": convertState(snapshot.state),
            "effects": [],
        ]
        if !cancelled.isEmpty {
            result["cancelled_effects"] = cancelled.map(convertCancelEffect)
        }
        result["navigation"] = convertNavigation(snapshot.state.navigation)
        result["ignored"] = false
        result["queued"] = false
        return result
    default:
        throw fail("unknown conformance input kind: \(kind)")
    }
}

func parseArgs(_ args: [String]) throws -> (sequencePath: String, outPath: String?) {
    var sequencePath: String?
    var outPath: String?
    var index = 0
    while index < args.count {
        let arg = args[index]
        if arg == "--out" {
            guard index + 1 < args.count else {
                throw fail("--out requires a value")
            }
            outPath = args[index + 1]
            index += 2
        } else if arg.hasPrefix("--out=") {
            outPath = String(arg.dropFirst("--out=".count))
            index += 1
        } else if arg.hasPrefix("-") {
            throw fail("unknown argument: \(arg)")
        } else if sequencePath == nil {
            sequencePath = arg
            index += 1
        } else {
            throw fail("unexpected argument: \(arg)")
        }
    }
    guard let sequencePath else {
        throw fail("sequence path is required")
    }
    return (sequencePath, outPath)
}

func jsonEqual(_ converted: Any, _ expected: Any?) -> Bool {
    guard let expected, let convertedObject = converted as? NSDictionary else {
        return false
    }
    return convertedObject.isEqual(expected)
}

func run() throws {
    let (sequencePath, outPath) = try parseArgs(Array(CommandLine.arguments.dropFirst()))
    let data = try Data(contentsOf: URL(fileURLWithPath: sequencePath))
    let sequence = try jsonDict(JSONSerialization.jsonObject(with: data))

    if let version = sequence["schema_version"] as? NSNumber, version.intValue != 1 {
        throw fail("unsupported schema_version: \(version.intValue) (expected 1)")
    }
    guard sequence["schema_version"] as? NSNumber != nil else {
        throw fail("unsupported schema_version: \(String(describing: sequence["schema_version"])) (expected 1)")
    }

    let configData = try jsonDict(sequence["config"])
    let config = SampleConfig(
        apiBaseUrl: try jsonString(configData["api_base_url"]),
        environment: try jsonString(configData["environment"]),
        maxItems: try jsonNumber(configData["max_items"]).uint32Value
    )
    let app = try SampleApp(config: config)

    let snapshot = app.snapshot()
    let name = sequence["name"] as? String ?? ""
    guard jsonEqual(convertState(snapshot.state), sequence["initial_state"]) else {
        throw fail("initial state mismatch: constructed state differs from initial_state in sequence '\(name)'")
    }
    guard jsonEqual(convertNavigation(snapshot.state.navigation), sequence["initial_navigation"]) else {
        throw fail("initial navigation mismatch: constructed navigation differs from initial_navigation in sequence '\(name)'")
    }

    var recordedSteps: [[String: Any]] = []
    for stepValue in try jsonArray(sequence["steps"]) {
        let step = try jsonDict(stepValue)
        var stepObject: [String: Any] = [:]
        if let label = step["label"], !(label is NSNull) {
            stepObject["label"] = label
        }
        let input = try jsonDict(step["input"])
        stepObject["input"] = step["input"]!
        stepObject["expected"] = try executeStep(app: app, input: input)
        recordedSteps.append(stepObject)
    }

    var output: [String: Any] = [
        "schema_version": sequence["schema_version"]!,
        "name": sequence["name"]!,
    ]
    if let description = sequence["description"], !(description is NSNull) {
        output["description"] = description
    }
    output["config"] = sequence["config"]!
    output["initial_state"] = sequence["initial_state"]!
    output["initial_navigation"] = sequence["initial_navigation"]!
    output["steps"] = recordedSteps

    var rendered = try JSONSerialization.data(
        withJSONObject: output,
        options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
    )
    rendered.append(0x0A)
    if let outPath {
        try rendered.write(to: URL(fileURLWithPath: outPath))
    } else {
        try FileHandle.standardOutput.write(contentsOf: rendered)
    }
}

do {
    try run()
} catch {
    FileHandle.standardError.write(Data("error: \(error)\n".utf8))
    exit(1)
}
