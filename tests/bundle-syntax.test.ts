import { expect, test } from "bun:test";
import { build, type Rolldown } from "vite";

// The plugin's page runs in the system WebKit: on macOS 12 that's Safari 15's, which can't parse a
// class static block (`static { … }`, Safari 16.4+). three.js has six, and with them in the bundle
// the 3D view's chunk failed to load there and the view stayed black. `build.target` lowers them.
test("the built page has no class static blocks (macOS 12's WebKit can't parse them)", async () => {
  // `bun test` sets NODE_ENV=test, which would bundle development React: check what ships instead
  const env = process.env.NODE_ENV;
  process.env.NODE_ENV = "production";
  let built: Rolldown.RolldownOutput | Rolldown.RolldownOutput[];
  try {
    built = (await build({ root: `${import.meta.dir}/..`, logLevel: "silent", build: { write: false, sourcemap: false } })) as typeof built;
  } finally {
    if (env === undefined) delete process.env.NODE_ENV;
    else process.env.NODE_ENV = env;
  }
  const files = (Array.isArray(built) ? built : [built]).flatMap((b) => b.output);
  const js = files.filter((f) => f.fileName.endsWith(".js"));
  expect(js.length).toBeGreaterThan(0);
  // a `static {` inside a string matches too; for this guard a false alarm is fine
  const blocks = js.flatMap((f) => {
    const code = f.type === "chunk" ? f.code : String(f.source);
    return [...code.matchAll(/\bstatic\s*\{/g)].map((m) => `${f.fileName}: …${code.slice(Math.max(0, m.index - 40), m.index + 40)}…`);
  });
  expect(blocks).toEqual([]);
}, 60_000);
