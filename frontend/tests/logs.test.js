import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

test("admin UI can view agent operation logs", () => {
  const main = fs.readFileSync(path.join(root, "src", "main.js"), "utf8");
  assert.match(main, /Operation logs/);
  assert.match(main, /\/api\/admin\/logs/);
  assert.match(main, /Copy token/);
});
