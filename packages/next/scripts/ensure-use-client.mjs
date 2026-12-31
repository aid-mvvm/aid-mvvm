import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const distDir = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "dist");

function visit(dir) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const fullPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      visit(fullPath);
    } else if (entry.isFile() && fullPath.endsWith(".js")) {
      const content = fs.readFileSync(fullPath, "utf8");
      if (!content.startsWith('"use client"') && !content.startsWith("'use client'")) {
        fs.writeFileSync(fullPath, `"use client";\n${content}`);
      }
    }
  }
}

if (fs.existsSync(distDir)) {
  visit(distDir);
}
