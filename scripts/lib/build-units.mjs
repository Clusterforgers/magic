// Which libraries a test build of one crate compiles that the build of the whole workspace does not hold, one to a line:
// `node scripts/lib/build-units.mjs CRATE..`. Such a library has other features, or a dependency that has, and the
// manifest of `crates/mtg-features` asks for what is missing (`docs/testing.md`, Build). Exits 1 when it names one.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";

/** The units cargo would build for `selection`, by a digest of the unit and all it depends on. */
function units(selection) {
  const args = ["test", "--offline", "--no-run", "--unit-graph", "-Z", "unstable-options", ...selection];
  const env = { ...process.env, RUSTC_BOOTSTRAP: "1" };
  const graph = JSON.parse(execFileSync("cargo", args, { env, maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "pipe"] }));
  const digests = new Map();
  const digest = (index) => {
    if (!digests.has(index)) {
      const { pkg_id, target, mode, platform, features, profile, dependencies } = graph.units[index];
      const under = dependencies.map((unit) => digest(unit.index)).sort();
      const text = JSON.stringify([pkg_id, target.name, target.kind, mode, platform, [...features].sort(), profile, under]);
      digests.set(index, createHash("sha256").update(text).digest("hex"));
    }
    return digests.get(index);
  };
  return new Map(graph.units.map((unit, index) => [digest(index), unit]));
}

const whole = units(["--workspace"]);
let found = 0;
for (const name of process.argv.slice(2)) {
  for (const [digest, unit] of units(["-p", name])) {
    if (!whole.has(digest)) {
      found += 1;
      console.log(`${name}: ${unit.pkg_id.split("#").pop()} ${unit.target.name} (${unit.mode}) [${unit.features.join(" ")}]`);
    }
  }
}
process.exitCode = found ? 1 : 0;
