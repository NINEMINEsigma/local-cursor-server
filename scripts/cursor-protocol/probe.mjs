// Reads installed Cursor descriptors and transport evidence without executing its bundles.
import { createHash } from 'node:crypto';
import { readFile, mkdir, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

const { values } = parseArgs({
  options: {
    app: { type: 'string' },
    out: { type: 'string' },
  },
});
if (!values.app) {
  throw new Error('Usage: node scripts/cursor-protocol/probe.mjs --app <Cursor/resources/app> [--out <report.json>]');
}

const app = resolve(values.app);
const pkg = JSON.parse(await readFile(join(app, 'package.json'), 'utf8'));
const product = JSON.parse(await readFile(join(app, 'product.json'), 'utf8'));
const paths = [
  'extensions/cursor-agent-host/dist/main.js',
  'extensions/cursor-always-local/dist/main.js',
  'out/vs/workbench/workbench.desktop.main.js',
];
const bundles = await Promise.all(paths.map(async (path) => {
  const bytes = await readFile(join(app, path));
  return {
    path,
    bytes: bytes.length,
    sha256: createHash('sha256').update(bytes).digest('hex'),
    source: bytes.toString('utf8'),
  };
}));

const messageNames = [
  'BidiRequestId', 'BidiAppendRequest', 'BidiAppendResponse',
  'BidiPollRequest', 'BidiPollResponse',
  'AgentClientMessage', 'AgentServerMessage', 'AgentRunRequest',
  'RequestedModel', 'ConversationAction', 'InteractionUpdate',
  'ExecClientMessage', 'ExecServerMessage',
  'KvClientMessage', 'KvServerMessage', 'SetBlobArgs', 'SetBlobResult',
  'GetBlobArgs', 'GetBlobResult', 'ClientHeartbeat', 'PrewarmRequest',
];

function descriptors(source) {
  const result = {};
  // Cursor 3.29 extension bundles encode protobuf-es metadata in static $().
  // Keep reference indexes verbatim: this report is evidence, not a full .proto generator.
  const pattern = /static \$\(\)\{return\["([A-Za-z][A-Za-z0-9_]*(?:\|[^"\r\n]*)?)"/g;
  for (const match of source.matchAll(pattern)) {
    const name = match[1].split('|', 1)[0];
    if (!messageNames.includes(name)) continue;
    if (result[name] && result[name].descriptor !== match[1]) {
      throw new Error(`Conflicting descriptors for ${name}; review the bundle format`);
    }
    result[name] = { offset: match.index, descriptor: match[1] };
  }
  for (const name of messageNames) {
    if (!result[name]) throw new Error(`Missing ${name}; review the bundle format`);
  }
  return result;
}

function evidence(source, token, before = 120, after = 220) {
  const offset = source.indexOf(token);
  if (offset < 0) throw new Error(`Missing transport evidence: ${token}`);
  return {
    token,
    offset,
    excerpt: source.slice(Math.max(0, offset - before), offset + token.length + after),
  };
}

const extensions = bundles.slice(0, 2).map(({ path, source }) => ({
  path,
  descriptors: descriptors(source),
  evidence: [
    evidence(source, 'dataBinary:', 160, 180),
    evidence(source, 'bidi_append_binary_encoding_disabled'),
    evidence(source, 'bidi_append_binary_encoding_disabled:{', 30, 80),
    evidence(source, 'bidiAppendBinaryEncodingDisabled.isOn', 50, 100),
    evidence(source, 'methods.runSSE'),
    evidence(source, 'text/event-stream'),
  ],
}));
for (const name of messageNames) {
  if (extensions[0].descriptors[name].descriptor !== extensions[1].descriptors[name].descriptor) {
    throw new Error(`Extension descriptors disagree for ${name}; investigate before updating the protocol`);
  }
}

const report = {
  cursor: { version: pkg.version, distro: pkg.distro, commit: product.commit, vscodeVersion: product.vscodeVersion },
  evidenceKind: 'installed-client-static-analysis',
  offsetUnit: 'UTF-16 code units in UTF-8 decoded JavaScript',
  sources: bundles.map(({ source: _source, ...metadata }) => metadata),
  extensions,
};
const json = `${JSON.stringify(report, null, 2)}\n`;
if (values.out) {
  const output = resolve(values.out);
  await mkdir(dirname(output), { recursive: true });
  await writeFile(output, json);
  process.stdout.write(`Cursor ${pkg.version}: ${messageNames.length} matching descriptors per extension; saved ${output}\n`);
} else {
  process.stdout.write(json);
}
