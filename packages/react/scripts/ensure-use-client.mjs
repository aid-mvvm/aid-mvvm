import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const distHooks = path.join(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
  "dist",
  "hooks.js",
);

if (fs.existsSync(distHooks)) {
  const content = fs.readFileSync(distHooks, "utf8");
  if (!content.startsWith('"use client";') && !content.startsWith("'use client';")) {
    fs.writeFileSync(distHooks, `"use client";\n${content}`);
  }
}
