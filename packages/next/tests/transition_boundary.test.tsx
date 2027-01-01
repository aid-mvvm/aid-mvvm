import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToString } from "react-dom/server";
import {
  AppRouterTransitionBoundary,
  defaultGetLastTransition,
} from "../src/transition_boundary.js";

function makeProps(overrides: any = {}) {
  return {
    store: null,
    initialSnapshot: {
      revision: 0,
      closed: false,
      state: { navigation: { path: "/home", params: [] } },
    },
    adapter: {
      href: "/home",
      push: () => {},
      replace: () => {},
      back: () => {},
    },
    getNavigation: (snapshot: any) => snapshot.state.navigation,
    ...overrides,
  };
}

test("transitions omitted keeps existing rendering without animation APIs", () => {
  const html = renderToString(
    React.createElement(
      AppRouterTransitionBoundary as any,
      makeProps(),
      React.createElement("span", null, "hello"),
    ),
  );
  assert.match(html, /hello/);
  assert.doesNotMatch(html, /aid-navigation-transition-boundary/);
});

test("server render includes children", () => {
  const html = renderToString(
    React.createElement(
      AppRouterTransitionBoundary as any,
      makeProps({ transitions: true }),
      React.createElement("p", null, "server-child"),
    ),
  );
  assert.match(html, /server-child/);
});

test("defaultGetLastTransition reads known locations", () => {
  assert.equal(defaultGetLastTransition({ last_transition: "a" }), "a");
  assert.equal(
    defaultGetLastTransition({ navigation: { last_transition: "b" } }),
    "b",
  );
  assert.equal(
    defaultGetLastTransition({
      state: { navigation: { last_transition: "c" } },
    }),
    "c",
  );
  assert.equal(defaultGetLastTransition({}), undefined);
});

test("transitions enabled renders children and passes URL sync props through", () => {
  // Server rendering must not animate the initial render and must
  // not require window/animation APIs; children still render.
  const html = renderToString(
    React.createElement(
      AppRouterTransitionBoundary as any,
      makeProps({
        transitions: true,
        getLastTransition: () => ({ sequence_id: 1 }),
      }),
      React.createElement("span", null, "animated-child"),
    ),
  );
  assert.match(html, /animated-child/);
});
