import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

test("frontend ships a key logo asset", () => {
  const logoPath = path.join(root, "public", "logo-key.svg");
  assert.equal(fs.existsSync(logoPath), true);
  const svg = fs.readFileSync(logoPath, "utf8");
  assert.match(svg, /<svg[\s>]/);
  assert.match(svg, /Key logo/);
});

test("admin page references the key logo", () => {
  const html = fs.readFileSync(path.join(root, "index.html"), "utf8");
  const main = fs.readFileSync(path.join(root, "src", "main.js"), "utf8");
  assert.match(html, /logo-key\.svg/);
  assert.match(main, /logo-key\.svg/);
});
