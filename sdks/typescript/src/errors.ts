/** Errors surfaced by the Zrima TypeScript SDK. */
export class ZrimaError extends Error {
  readonly code: "MODEL_LOAD" | "INFERENCE" | "MODEL_IO" | "INVALID_ARGUMENT";

  constructor(
    code: "MODEL_LOAD" | "INFERENCE" | "MODEL_IO" | "INVALID_ARGUMENT",
    message: string,
    options?: { cause?: unknown },
  ) {
    super(message, options);
    this.name = "ZrimaError";
    this.code = code;
  }
}
