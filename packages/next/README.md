# @aid-mvvm/next

Next.js App Router adapter for `@aid-mvvm/react`. Navigation is treated
as state held by the client-core store: the adapter renders the current
navigation state and keeps the App Router URL in sync with it, feeding
URL changes back into the Rust router as events without loops. WASM is
not initialized on the server.

## Overview

This package is the Next.js App Router adapter built on
`@aid-mvvm/react`. It connects the client-core store, which holds the
app's navigation state, to the Next.js App Router URL.

Navigation is state. The adapter renders the router's current
navigation state and keeps the Next.js App Router URL in sync with
it. It calls `push`, `replace`, and `back` only to reflect that state;
it does not treat URL changes as navigation commands of its own.

## URL synchronization

URL changes, including browser back and forward, are fed into the Rust
router as events. A URL that matches the previous navigation entry is
sent as a back navigation event. Other URL changes are sent as
`open_deep_link`. The updated navigation state is then rendered.

URL updates requested by the adapter itself are not fed back, so the
two directions do not loop.

A rejected URL change returns a typed error and replaces the URL with
the href of the current navigation state.

## Server rendering

Do not initialize WASM on the server. Follow
`packages/react/README.md`.

Render a deterministic initial snapshot, or a matching static shell,
on the server. The client renders that same initial snapshot first.
Load the app's WASM only on the client after hydration, then render
live navigation state. The server output and the client's first render
must match.

After the store loads, if the browser URL differs from the navigation
state, the adapter sends that URL to the router once as a deep link.

## Public API

- `hrefFromSerializedRoute` / `hrefFromNavigationLocation` — build a
  path plus query string from a serialized route.
- `AppRouterAdapter` and `useNextAppRouterAdapter` — structural adapter
  over `next/navigation` (`usePathname`, `useSearchParams`, `useRouter`).
- `useAppRouterNavigation` — hook returning the current snapshot,
  navigation location, href, and last typed error.
- `AppRouterNavigationBoundary` — client component rendering children
  with the current navigation location; safe with a `null` store for
  server rendering.

## Dependencies

The package depends on `@aid-mvvm/react`. In this repository that
dependency is the local package.

Peer dependencies are React 19 and Next.js 16.

## Navigation transitions

`AppRouterTransitionBoundary` is opt-in with `transitions={true}`. Without
it, `AppRouterNavigationBoundary` behavior is unchanged.

```tsx
"use client";

import { AppRouterTransitionBoundary } from "@aid-mvvm/next";

export function NavigationShell({ children }) {
  return (
    <AppRouterTransitionBoundary transitions={true}>
      {children}
    </AppRouterTransitionBoundary>
  );
}
```

The transition boundary preserves URL synchronization: navigation state
continues to be rendered from the client-core store, and URL changes are
fed back into the Rust router as events without loops.

Initial load, hydration, deep links, and restores do not animate. Browser
back animates as a reverse transition, reversing the slide direction of the
corresponding forward transition.

The optional `sourceElementPresent` prop indicates whether the source element
for a zoom transition is present; omitting it preserves the existing
behavior.

The React and Next.js adapters share the web transition planner and replay
the same shared conformance fixture, copied to
[packages/react/tests/fixtures/navigation_transitions.json](../react/tests/fixtures/navigation_transitions.json),
with its source commit recorded in
[packages/react/tests/fixtures/navigation_transitions.source.json](../react/tests/fixtures/navigation_transitions.source.json).

## Testing

Tests generate bindings from `samples/sample-client-core` with
`samples/sample-client-core/scripts/build-wasm-bindings.sh --target nodejs`
and set `AID_WASM_BINDINGS_DIR` to that output directory.

```bash
npm ci
npm run typecheck
npm test
npm run build
```
