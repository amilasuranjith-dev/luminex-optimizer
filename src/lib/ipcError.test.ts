import { describe, expect, it } from "vitest";
import { formatIpcError } from "./ipcError";

describe("formatIpcError", () => {
  it("extracts the message from a Tauri IpcError object", () => {
    expect(
      formatIpcError({
        code: "VALIDATION_ERROR",
        message: "The selected line is not a checkbox goal",
        retryable: false,
      })
    ).toBe("The selected line is not a checkbox goal");
  });

  it("falls back to the IpcError code when no message is present", () => {
    expect(formatIpcError({ code: "MODULE_ERROR_AI_STUDIO" })).toBe("MODULE_ERROR_AI_STUDIO");
    expect(formatIpcError({ code: 42 })).toBe("Error code 42");
  });

  it("reads Error instances and plain strings", () => {
    expect(formatIpcError(new Error("Request timed out after 30s"))).toBe(
      "Request timed out after 30s"
    );
    expect(formatIpcError("already a string")).toBe("already a string");
  });

  it("never renders [object Object] for unknown values", () => {
    expect(formatIpcError({ detail: "something failed" })).toBe('{"detail":"something failed"}');
    expect(formatIpcError({})).toBe("Unknown error");
    expect(formatIpcError(null)).toBe("Unknown error");
    expect(formatIpcError(undefined)).toBe("Unknown error");
    expect(formatIpcError(123)).toBe("123");
    expect(formatIpcError("")).toBe("Unknown error");

    const circular: Record<string, unknown> = {};
    circular.self = circular;
    expect(formatIpcError(circular)).toBe("Unknown error");
  });
});
