/**
 * JSONC-preserving settings edits for the settings UI.
 *
 * Uses Microsoft's `jsonc-parser` `modify` + `applyEdits` so comments and
 * existing formatting survive UI saves (M1 ruling).
 */

import {
  applyEdits,
  modify,
  parse as parseJsonc,
  type JSONPath,
  type ParseError,
} from "jsonc-parser";

export type JsoncValue = null | boolean | number | string | JsoncValue[] | {
  [key: string]: JsoncValue;
};

export interface JsoncEditOptions {
  /** Formatting for newly inserted properties. Defaults preserve a 2-space indent. */
  tabSize?: number;
  insertSpaces?: boolean;
  eol?: "\n" | "\r\n";
}

const DEFAULT_FORMAT: Required<JsoncEditOptions> = {
  tabSize: 2,
  insertSpaces: true,
  eol: "\n",
};

/** Parse JSONC; returns value + parse errors (does not throw). */
export function parseSettingsJsonc(text: string): {
  value: JsoncValue | undefined;
  errors: ParseError[];
} {
  const errors: ParseError[] = [];
  const value = parseJsonc(text, errors, {
    allowTrailingComma: true,
    disallowComments: false,
  }) as JsoncValue | undefined;
  return { value, errors };
}

/**
 * Set (or insert) a value at `path` while preserving comments and formatting.
 * Pass `undefined` as `value` to remove the property.
 */
export function setJsoncPath(
  text: string,
  path: JSONPath,
  value: JsoncValue | undefined,
  opts?: JsoncEditOptions,
): string {
  const formatting = { ...DEFAULT_FORMAT, ...opts };
  const edits = modify(text, path, value, {
    formattingOptions: {
      tabSize: formatting.tabSize,
      insertSpaces: formatting.insertSpaces,
      eol: formatting.eol,
    },
  });
  return applyEdits(text, edits);
}

/** Apply several path updates in sequence against the same document. */
export function setJsoncPaths(
  text: string,
  updates: Array<{ path: JSONPath; value: JsoncValue | undefined }>,
  opts?: JsoncEditOptions,
): string {
  let next = text;
  for (const update of updates) {
    next = setJsoncPath(next, update.path, update.value, opts);
  }
  return next;
}
