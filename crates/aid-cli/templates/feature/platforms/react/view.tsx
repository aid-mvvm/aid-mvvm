import type { __FEATURE_PASCAL__State, __FEATURE_PASCAL__Event } from "./types";

// Renders the __FEATURE_PASCAL__ state snapshot (including navigation state)
// and sends events back to the client core.
export function __FEATURE_PASCAL__View({ state, onEvent }: { state: __FEATURE_PASCAL__State; onEvent: (event: __FEATURE_PASCAL__Event) => void }) {
  return (
    <div>
      <ul>{state.items.map((item) => <li key={item.id}>{item.title}</li>)}</ul>
      <button onClick={() => onEvent({ kind: "load" })}>Load</button>
      <p>Route: {String(state.navigation.active_route())}</p>
    </div>
  );
}
