// Monta o latest.json do updater a partir do instalador NSIS e da assinatura
// gerados pelo `tauri build` (ver docs/RELEASING.md). Não publica nada.
// Uso: bun scripts/updater-manifest.ts 0.1.1 "Notas" [--base-url URL]
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [version, notes = "", ...rest] = process.argv.slice(2);
if (!version || !/^\d+\.\d+\.\d+$/.test(version)) {
  console.error('Uso: bun scripts/updater-manifest.ts X.Y.Z "Notas" [--base-url URL]');
  process.exit(1);
}
const baseIndex = rest.indexOf("--base-url");
const baseUrl =
  baseIndex >= 0
    ? rest[baseIndex + 1]
    : `https://github.com/leonardonasc/scout-jobs/releases/download/v${version}`;
const dir = join("src-tauri", "target", "release", "bundle", "nsis");
const installer = `Scout_${version}_x64-setup.exe`;
const sigPath = join(dir, `${installer}.sig`);
if (!existsSync(join(dir, installer)) || !existsSync(sigPath)) {
  console.error(`Não achei ${installer} e ${installer}.sig em ${dir}.`);
  process.exit(1);
}
const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature: readFileSync(sigPath, "utf8").trim(),
      url: `${baseUrl}/${installer}`,
    },
  },
};
writeFileSync(join(dir, "latest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`latest.json gravado em ${dir}`);
