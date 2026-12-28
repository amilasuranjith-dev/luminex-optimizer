/**
 * Formats unknown IPC/JS errors into a user-visible string.
 *
 * Tauri commands reject with `IpcError` objects shaped like `{ code, message, retryable }`,
 * which `String(err)` would render as `"[object Object]"`. This helper prefers the readable
 * message, falling back to the error code, a JSON representation, or a generic label.
 */
export function formatIpcError(err: unknown): string {
  if (typeof err === "string") {
    return err.trim().length > 0 ? err : "Unknown error";
  }
  if (err instanceof Error) {
    if (err.message.trim().length > 0) return err.message;
    return err.name.trim().length > 0 ? err.name : "Unknown error";
  }
  if (typeof err === "object" && err !== null) {
    const record = err as Record<string, unknown>;
    const message = record.message;
    if (typeof message === "string" && message.trim().length > 0) {
      return message;
    }
    const code = record.code;
    if (typeof code === "string" && code.trim().length > 0) {
      return code;
    }
    if (typeof code === "number") {
      return `Error code ${code}`;
    }
    try {
      const serialized = JSON.stringify(record);
      if (serialized && serialized !== "{}" && serialized !== "null") {
        return serialized;
      }
    } catch {
      // Circular or otherwise non-serializable objects fall through to the generic label.
    }
    return "Unknown error";
  }
  if (err === null || err === undefined) return "Unknown error";
  return String(err);
}
