package app.platforms

// Renders the __FEATURE_PASCAL__ state snapshot (including navigation state)
// and sends events back to the client core.
@Composable
fun __FEATURE_PASCAL__Screen(state: __FEATURE_PASCAL__State, onEvent: (__FEATURE_PASCAL__Event) -> Unit) {
    Column {
        state.items.forEach { item -> Text(item.title) }
        Button(onClick = { onEvent(__FEATURE_PASCAL__Event.Load) }) {
            Text("Load")
        }
        Text("Route: ${state.navigation.activeRoute()}")
    }
}
