// A paired synthetic run through the same Linux sandbox as the operator CLI.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import assert from 'node:assert/strict';
import { doctor } from '../harness/local/sandbox.mjs';
import { git, prepare, run } from '../harness/local/workflow.mjs';
import { exportReview } from '../harness/local/review-export.mjs';

// All synthetic controller inputs must stay private even on group-sharing hosts.
process.umask(process.umask() | 0o077);
const capability = await doctor();
if (!capability.ok) throw new Error(capability.reason);
const root = fs.mkdtempSync(path.join(fs.realpathSync(os.tmpdir()), 'harness-demo-'));
try {
  const repo = path.join(root, 'repo'), toolsDirectory = path.join(root, 'tools');
  const packet = 'specs/greeting', packetDir = path.join(repo, packet);
  fs.mkdirSync(packetDir, { recursive: true });
  fs.mkdirSync(toolsDirectory);
  for (const [name, content] of Object.entries({
    'requirements.md': 'Synthetic demonstration. The greeting file must contain hello followed by a newline. The reviewer is a fixed fixture. The demo discards its source runs after export.',
    'acceptance-tests.md': 'Read greeting.txt and compare its bytes with hello followed by one newline.',
    'design.md': 'A single text file.', 'tasks.json': '[]', 'handoff.md': 'Review the candidate greeting.',
  })) fs.writeFileSync(path.join(packetDir, name), content + '\n');
  fs.writeFileSync(path.join(repo, 'greeting.txt'), 'pending\n');
  git(repo, 'init', '-q'); git(repo, 'add', '.'); git(repo, 'commit', '-qm', 'Greeting demo base');
  const allowedSigners = path.join(root, 'allowed_signers');
  fs.writeFileSync(allowedSigners, '# Demo stops before signing.\n');
  for (const [name, body] of Object.entries({
    worker: "fs.writeFileSync('greeting.txt', process.argv[2] + '\\n');",
    verifier: "if (fs.readFileSync('greeting.txt', 'utf8') !== 'hello\\n') {console.error('Expected hello followed by a newline');process.exit(1);}",
    reviewer: "const {baseCommit,candidateCommit}=JSON.parse(fs.readFileSync(0)); console.log(JSON.stringify({schemaVersion:1, baseCommit,candidateCommit,verdict:'pass',findings:[]}));",
  })) fs.writeFileSync(path.join(toolsDirectory, name + '.mjs'), "import fs from 'node:fs';\n" + body + '\n');
  for (const [label, greeting, state] of [['known-bad', 'helo', 'failed'], ['corrected', 'hello', 'awaiting-decision']]) {
    const configFile = path.join(root, label + '.json');
    const cmd = role => [process.execPath, path.join(toolsDirectory, role + '.mjs')];
    fs.writeFileSync(configFile, JSON.stringify({ schemaVersion: 1, toolsDirectory, allowedSigners,
      runtimePaths: [...new Set(['/usr', '/bin', '/lib', '/lib64', path.dirname(process.execPath)])].filter(fs.existsSync),
      worker: [...cmd('worker'), greeting], verifier: cmd('verifier'), reviewer: cmd('reviewer'),
      deadlineMs: 10000, maxOutputBytes: 32768 }));
    const prepared = await prepare({ repo, packet, configFile, store: path.join(root, 'runs') });
    const result = await run(prepared.root);
    assert.equal(result.state, state, result.failure);
    if (label === 'known-bad') assert.match(result.failure, /verifier failed: 1/);
    console.log(label, exportReview(prepared.root).index);
  }
} finally { fs.rmSync(root, { recursive: true, force: true }); }
