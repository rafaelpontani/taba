// Tests of bench/remote.sh (bench/run.sh --target ssh) that need no Docker and no SSH: a fake ssh
// (bench/testdata/fake-ssh.sh) runs the "host" commands on this machine, in a temporary home folder.
//   node --test bench/remote.test.mjs
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));

// A fake host (its home folder) and a local results folder, removed at the end of each test.
function sandbox() {
  const home = mkdtempSync(join(tmpdir(), 'bench-host-'));
  const results = mkdtempSync(join(tmpdir(), 'bench-results-'));
  const env = {
    ...process.env,
    BENCH_SSH: `bash ${join(here, 'testdata', 'fake-ssh.sh').replaceAll('\\', '/')}`,
    BENCH_REMOTE_ENV: join(home, 'none.env'),
    BENCH_RESULTS_DIR: results.replaceAll('\\', '/'),
    FAKE_SSH_HOME: home.replaceAll('\\', '/'),
  };
  const bash = (script, ...args) => spawnSync('bash', [join(here, script), ...args], { encoding: 'utf8', env, timeout: 120000 });
  return { home, results, bash, done: () => { rmSync(home, { recursive: true, force: true }); rmSync(results, { recursive: true, force: true }); } };
}

/// UC: UC-BNC-008
test('--target ssh copies the code to the host with LF line endings and runs the plan there', () => {
  const s = sandbox();
  try {
    const r = s.bash('run.sh', '--target', 'ssh', '--host', 'me@host', '--dry-run', '--systems', 'taba');
    assert.equal(r.status, 0, r.stderr + r.stdout);
    assert.match(r.stdout, /== Copying the code/);
    assert.match(r.stdout, /sistemas:\s+taba/);
    const src = join(s.home, 'taba-bench', 'src');
    for (const f of ['Dockerfile', 'Cargo.lock', 'bench/run.sh', 'bench/lib.sh', 'connectors/omb/OMB_VERSION', 'crates/taba-node/Cargo.toml']) {
      assert.ok(existsSync(join(src, f)), f);
    }
    for (const f of ['bench/run.sh', 'bench/lib.sh', 'bench/profile-quick', 'Dockerfile']) {
      assert.doesNotMatch(readFileSync(join(src, f), 'utf8'), /\r/, `${f} kept a CR`);
    }
    assert.ok(!existsSync(join(src, 'doc')), 'only what the run needs is copied');
  } finally { s.done(); }
});

/// UC: UC-BNC-008
test('a remote run is started in the background, followed, and its log and exit code come back', () => {
  const s = sandbox();
  try {
    // An unknown profile makes run.sh fail at once on the host: the whole cycle without Docker.
    const r = s.bash('run.sh', '--target', 'ssh', '--host', 'me@host', '--profile', 'nonexistent');
    assert.notEqual(r.status, 0);
    assert.match(r.stdout, /== Started (\S+) on me@host/);
    assert.match(r.stdout + r.stderr, /perfil desconhecido: nonexistent/, 'the log is followed');
    const id = /== Started (\S+)/.exec(r.stdout)[1];
    assert.match(readFileSync(join(s.results, `${id}.log`), 'utf8'), /perfil desconhecido/);
    assert.equal(readFileSync(join(s.results, `${id}.exit`), 'utf8').trim(), '1');
    const st = s.bash('remote.sh', 'status', '--host', 'me@host');
    assert.equal(st.status, 0, st.stderr);
    assert.match(st.stdout, new RegExp(`run:\\s+${id} \\(finished, exit code 1\\)`));
  } finally { s.done(); }
});

/// UC: UC-BNC-008
test('the remote run refuses a missing host, a remote flag without --target ssh and a missing run', () => {
  const s = sandbox();
  try {
    let r = s.bash('remote.sh', 'run');
    assert.notEqual(r.status, 0);
    assert.match(r.stderr, /no host: pass --host user@ip or set BENCH_HOST in bench\/remote.env/);
    r = s.bash('run.sh', '--host', 'me@host', '--dry-run');
    assert.notEqual(r.status, 0);
    assert.match(r.stderr, /--host needs --target ssh/);
    r = s.bash('run.sh', '--target', 'cloud', '--dry-run');
    assert.notEqual(r.status, 0);
    assert.match(r.stderr, /unknown target: cloud/);
    r = s.bash('remote.sh', 'fetch', '--host', 'me@host', 'nothing-here');
    assert.notEqual(r.status, 0);
    assert.match(r.stderr, /no run nothing-here on this host/);
  } finally { s.done(); }
});
