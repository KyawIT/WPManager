// Collects the installers under fixed names and writes latest.json, which installed copies of
// WPManager read to find updates.
// Usage: node scripts/prepare-release.mjs <version> <owner/repository> <output folder>
import { copyFileSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [version, repository, out] = process.argv.slice(2);
if (!version || !repository || !out) throw new Error('version, repository and output are required');
const bundle = 'src-tauri/target/release/bundle';
mkdirSync(out, { recursive: true });

function take(folder, extension, name) {
  const dir = join(bundle, folder);
  const files = readdirSync(dir).filter((f) => f.includes(`_${version}_`) && f.endsWith(extension));
  if (files.length !== 1) throw new Error(`expected one ${extension} for ${version} in ${dir}`);
  copyFileSync(join(dir, files[0]), join(out, name));
  return {
    url: `https://github.com/${repository}/releases/download/v${version}/${name}`,
    signature: readFileSync(join(dir, `${files[0]}.sig`), 'utf8').trim(),
  };
}

const setup = take('nsis', '-setup.exe', 'WPManager-Setup.exe');
const msi = take('msi', '.msi', 'WPManager.msi');
const latest = {
  version,
  pub_date: new Date().toISOString(),
  platforms: { 'windows-x86_64': setup, 'windows-x86_64-nsis': setup, 'windows-x86_64-msi': msi },
};
writeFileSync(join(out, 'latest.json'), JSON.stringify(latest, null, 2));
