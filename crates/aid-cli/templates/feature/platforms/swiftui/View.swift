import SwiftUI

// Renders the __FEATURE_PASCAL__ state snapshot (including navigation state)
// and sends events back to the client core.
struct __FEATURE_PASCAL__View: View {
    let state: __FEATURE_PASCAL__State
    let send: (__FEATURE_PASCAL__Event) -> Void

    var body: some View {
        List(state.items) { item in
            Text(item.title)
        }
        .navigationTitle("Items")
        .toolbar {
            Button("Load") { send(.load) }
        }
        Text("Route: \(String(describing: state.navigation.activeRoute()))")
    }
}
