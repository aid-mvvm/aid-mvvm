export type ClientCoreError<Failure = unknown> =
  | { kind: "domain"; error: Failure }
  | { kind: "unmapped"; message: string; cause: unknown };

export function isDomainError(value: unknown): value is { kind: string } {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { kind?: unknown }).kind === "string"
  );
}

export function errorMessage(value: unknown): string {
  if (value instanceof Error) {
    return value.message;
  }
  if (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { message?: unknown }).message === "string"
  ) {
    return (value as { message: string }).message;
  }
  return String(value);
}

export function toClientCoreError<Failure = unknown>(
  error: unknown,
): ClientCoreError<Failure> {
  if (isDomainError(error)) {
    return { kind: "domain", error: error as Failure };
  }
  return { kind: "unmapped", message: errorMessage(error), cause: error };
}

export class ClientCoreException extends Error {
  readonly error: ClientCoreError;

  constructor(error: ClientCoreError) {
    super(
      error.kind === "unmapped"
        ? error.message
        : errorMessage(error.error),
    );
    this.name = "ClientCoreException";
    this.error = error;
  }
}

export type Result<Value, Failure = unknown> =
  | { ok: true; value: Value }
  | { ok: false; error: ClientCoreError<Failure> };
