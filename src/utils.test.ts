import test from "node:test";
import assert from "node:assert/strict";
import { formatBytes, formatCount, formatTimestamp } from "./utils.ts";

test("formatBytes formats folders, zero, bytes, KB, MB, and GB", () => {
  assert.equal(formatBytes(0, true), "Folder");
  assert.equal(formatBytes(0, false), "0 B");
  assert.equal(formatBytes(512, false), "512\u00A0B");
  assert.equal(formatBytes(1024, false), "1.0\u00A0KB");
  assert.equal(formatBytes(1536, false), "1.5\u00A0KB");
  assert.equal(formatBytes(1024 * 1024, false), "1.0\u00A0MB");
  assert.equal(formatBytes(2.5 * 1024 * 1024 * 1024, false), "2.5\u00A0GB");
});

test("formatCount formats integers with locale grouping", () => {
  assert.equal(formatCount(0), "0");
  assert.equal(formatCount(42), "42");
  assert.match(formatCount(12345), /^12,?345$/);
});

test("formatTimestamp handles zero and valid timestamps", () => {
  assert.equal(formatTimestamp(0), "Unknown");
  const formatted = formatTimestamp(1_700_000_000);
  assert.notEqual(formatted, "Unknown");
  assert.ok(formatted.length > 4);
});
