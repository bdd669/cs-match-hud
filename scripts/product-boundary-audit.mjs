import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { extname, join, relative } from 'node:path';
import { root } from './load-env.mjs';

const ignoredDirectories = new Set([
  '.git',
  '.agents',
  'node_modules',
  'dist',
  'release',
  'target',
  'bin',
  'obj',
  'AppPackages',
]);
const textExtensions = new Set([
  '', '.cs', '.csproj', '.css', '.html', '.js', '.json', '.md', '.mjs', '.ps1',
  '.resw', '.rs', '.sln', '.toml', '.ts', '.tsx', '.vue', '.xaml', '.xml', '.yml', '.yaml',
]);
const forbiddenPaths = [
  'src/platforms/',
  'src/core/ai/',
  'src/core/comments/',
  'src/core/match/',
  'src-tauri/src/ai.rs',
  'src-tauri/src/comments.rs',
  'src-tauri/src/match_history.rs',
  'src-tauri/src/platform/',
];
const legacyWidgetAllowlist = new Set([
  'gamebar-widget/install-user.ps1',
  'gamebar-widget/README.md',
]);
const forbiddenContent = [
  ['old npm identity', /\bcs-match-helper\b/i],
  ['old Rust identity', /\bcs_match_helper\b/i],
  ['old Tauri identifier', /com\.csmatchhelper\.desktop/i],
  ['old localStorage prefix', /\bcsmh-/i],
  ['old localStorage namespace', /cs-match-helper\./i],
  ['old local data directory', /LOCALAPPDATA[^\r\n]*CSMatchHelper/i],
  ['matchmaking platform source', /(?:platforms[\\/]5e|platforms[\\/]perfect|MatchAssistantView|PlatformSelectView)/i],
];
const oldWidgetIdentity = /CSMatchHelper\.(?:GameBarWidget|CounterStrafingHudWidget)/;

function walk(directory, output = []) {
  for (const name of readdirSync(directory)) {
    if (ignoredDirectories.has(name)) continue;
    const absolute = join(directory, name);
    const info = statSync(absolute);
    if (info.isDirectory()) walk(absolute, output);
    else output.push(absolute);
  }
  return output;
}

const violations = [];
for (const absolute of walk(root)) {
  const path = relative(root, absolute).replaceAll('\\', '/');
  if (path === 'scripts/product-boundary-audit.mjs') continue;
  if (forbiddenPaths.some((prefix) => path === prefix || path.startsWith(prefix))) {
    violations.push(`${path}: forbidden matchmaking-assistant path`);
    continue;
  }
  if (!textExtensions.has(extname(path))) continue;
  const content = readFileSync(absolute, 'utf8');
  for (const [label, pattern] of forbiddenContent) {
    if (pattern.test(content)) violations.push(`${path}: ${label}`);
  }
  if (oldWidgetIdentity.test(content) && !legacyWidgetAllowlist.has(path)) {
    violations.push(`${path}: old Helper Widget identity outside the migration allowlist`);
  }
}

for (const required of [
  'src/mainview/views/HudWorkbenchView.vue',
  'src-tauri/src/counter_strafing/mod.rs',
  'gamebar-widget/CSMatchHudWidget/Package.appxmanifest',
]) {
  if (!existsSync(join(root, required))) violations.push(`${required}: required HUD boundary is missing`);
}

if (violations.length > 0) {
  console.error('CS Match HUD product-boundary audit failed:');
  for (const violation of violations) console.error(`  - ${violation}`);
  process.exit(1);
}

console.log('CS Match HUD product-boundary audit passed.');
