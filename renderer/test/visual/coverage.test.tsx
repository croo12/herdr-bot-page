import assert from "node:assert/strict";
import { existsSync, globSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { parseSync } from "@swc/core";

function containsJsx(value: unknown): boolean {
  if (!value || typeof value !== "object") return false;
  if ("type" in value && (value.type === "JSXElement" || value.type === "JSXFragment")) return true;
  return Object.values(value).some(containsJsx);
}

test("each renderer UI source that renders JSX has light and dark reference images", () => {
  const src = new URL("../../src/", import.meta.url);
  const sources = globSync("**/*.tsx", { cwd: fileURLToPath(src) })
    .map((file) => file.replaceAll("\\", "/"))
    .filter((file) => file === "app/App.tsx" || file.includes("/ui/"))
    .filter((file) =>
      containsJsx(
        parseSync(readFileSync(new URL(file, src), "utf8"), { syntax: "typescript", tsx: true }),
      ),
    );
  const index = readFileSync(new URL("./README.md", import.meta.url), "utf8");
  const indexedSources: string[] = [];
  for (const line of index.split("\n")) {
    if (!line.includes("](../../src/")) continue;
    const [source, light, dark] = [...line.matchAll(/\]\(([^)]+)\)/g)].map((match) => match[1]);
    assert.ok(source && light && dark, "Each row needs a source and two baseline links");
    indexedSources.push(source.slice("../../src/".length));
    assert.ok(light.startsWith("snapshots/light/") && light.endsWith(".png"), light);
    assert.equal(dark, light.replace("/light/", "/dark/"));
    for (const path of [light, dark]) {
      assert.ok(existsSync(new URL(path, import.meta.url)), source + " is missing " + path);
    }
  }
  assert.deepEqual(indexedSources.sort(), sources.sort(), "Update the component screenshot index");
});
