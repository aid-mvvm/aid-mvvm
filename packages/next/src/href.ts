export interface NavigationParam {
  key: string;
  value: string;
}

export interface SerializedRoute {
  path: string;
  params: NavigationParam[];
}

export interface NavigationLocation {
  current_route: { kind: string } & Record<string, unknown>;
  serialized_current?: SerializedRoute;
  serializedCurrent?: SerializedRoute;
  [key: string]: unknown;
}

export function hrefFromSerializedRoute(serialized: SerializedRoute): string {
  const path = serialized.path ?? "/";
  const params = serialized.params ?? [];
  if (params.length === 0) {
    return path;
  }
  const query = params
    .map(
      (param) =>
        `${encodeURIComponent(param.key)}=${encodeURIComponent(String(param.value))}`,
    )
    .join("&");
  return `${path}?${query}`;
}

export function hrefFromNavigationLocation(
  navigation: NavigationLocation,
): string {
  const serialized = navigation.serialized_current ?? navigation.serializedCurrent;
  if (serialized) {
    return hrefFromSerializedRoute(serialized);
  }
  return "/";
}
