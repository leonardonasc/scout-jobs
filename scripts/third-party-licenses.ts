// Gera src/features/about/licenses.json: nome, versão e licença de cada
// dependência distribuída (crates Rust normais para Windows x64 e pacotes
// npm de produção). Rode de novo depois de mudar dependências:
//   bun scripts/third-party-licenses.ts
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

type Entry = { name: string; version: string; license: string };

function rustEntries(): Entry[] {
  const result = Bun.spawnSync([
    "cargo",
    "metadata",
    "--format-version",
    "1",
    "--locked",
    "--filter-platform",
    "x86_64-pc-windows-msvc",
    "--manifest-path",
    "src-tauri/Cargo.toml",
  ]);
  if (result.exitCode !== 0) throw new Error(result.stderr.toString());
  const meta = JSON.parse(result.stdout.toString());
  const packages = new Map<string, { name: string; version: string; license: string | null }>(
    meta.packages.map((pkg: { id: string; name: string; version: string; license: string | null }) => [pkg.id, pkg]),
  );
  const nodes = new Map<string, { deps: { pkg: string; dep_kinds: { kind: string | null }[] }[] }>(
    meta.resolve.nodes.map((node: { id: string }) => [node.id, node]),
  );
  const root: string = meta.resolve.root;
  const seen = new Set<string>();
  const queue = [root];
  while (queue.length > 0) {
    const id = queue.pop() as string;
    if (seen.has(id)) continue;
    seen.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      if (dep.dep_kinds.some((kind) => kind.kind === null)) queue.push(dep.pkg);
    }
  }
  seen.delete(root);
  return [...seen].map((id) => {
    const pkg = packages.get(id);
    return {
      name: pkg?.name ?? id,
      version: pkg?.version ?? "",
      license: pkg?.license ?? "ver o pacote",
    };
  });
}

function webEntries(): Entry[] {
  const root = JSON.parse(readFileSync("package.json", "utf8"));
  const seen = new Map<string, Entry>();
  const queue: string[] = Object.keys(root.dependencies ?? {});
  while (queue.length > 0) {
    const name = queue.pop() as string;
    if (seen.has(name)) continue;
    let pkg: {
      version: string;
      license?: string | { type?: string };
      dependencies?: Record<string, string>;
    };
    try {
      pkg = JSON.parse(readFileSync(join("node_modules", name, "package.json"), "utf8"));
    } catch {
      continue;
    }
    const license =
      typeof pkg.license === "string" ? pkg.license : (pkg.license?.type ?? "ver o pacote");
    seen.set(name, { name, version: pkg.version, license });
    queue.push(...Object.keys(pkg.dependencies ?? {}));
  }
  return [...seen.values()];
}

const byName = (a: Entry, b: Entry) =>
  a.name.localeCompare(b.name) || a.version.localeCompare(b.version);
const output = { rust: rustEntries().sort(byName), web: webEntries().sort(byName) };
writeFileSync("src/features/about/licenses.json", `${JSON.stringify(output)}\n`);
console.log(`rust: ${output.rust.length}, web: ${output.web.length}`);
