# Workflow: branches, pull requests and releases

> Moved from [AGENTS.md](../AGENTS.md), which keeps the rules every task needs. Paths and commands are relative to the repository root.

```
feature branch ──PR──▶ release ── release.yml ──▶ vX.Y.Z-rc.N   (candidate: images, packages, Release)
                          │
                          └──PR "Release vX.Y.Z"──▶ main ── release.yml ──▶ vX.Y.Z   (final)
                                                     │
                          release ◀──PR (back-merge)─┘
```

1. **Work on a branch created from `release`** (`feat/...`, `fix/...`, `docs/...`, `ci/...`) and open a pull request **to `release`**. `ci.yml` builds and tests the server, both connectors and the chart and lints the workflows; the pull request can only be merged with every required check green. Merge with a **merge commit** (no squash, no rebase): the commit types inside are what compute the version.
2. **Merging into `release` publishes a candidate** when the commits include `feat`, `fix` or `perf`: `release.yml` builds, tests, publishes `vX.Y.Z-rc.N` everywhere (as a pre-release) and runs the `verify` job. `docs`, `test`, `chore`, `ci` and `refactor` only run the builds.
3. **Test the candidate** before promoting it. `docker/validate.sh` (three-node cluster, crash and drain of nodes, no message loss, S3 backup and restore) already ran in the `validate` job of `release.yml`, on the candidate's images, before its tag: a candidate that exists passed it. By hand: the chart tests (`deploy/helm/tests/run.sh`) when the chart changed; `connectors/csharp/scripts/integration.sh` when the C# connector changed.
4. **Promote with a pull request `release → main`** titled "Release vX.Y.Z". Merging it publishes the final `vX.Y.Z` (and moves `latest`, `vX.Y`, `vX`).
5. **Merge `main` back into `release`** with a pull request, so the two do not diverge. The next cycle starts on `release`.

**Pinned dependencies (OpenSSF Scorecard), before every pull request to `release` or `main`:** run `.github/scripts/pinned-deps.sh` (the Scorecard check `Pinned-Dependencies` on the working tree; needs Docker outside Linux) and leave it with no warning. Every dependency that a Dockerfile, a workflow or a shell script downloads is pinned by hash: images as `image:tag@sha256:<digest>`, actions by commit SHA, `npm ci` with a committed `package-lock.json` (never `npm install` or `npm i <package>`), `pip install --require-hashes -r <file>` (never a bare `pip install <package>`), and a downloaded binary checked by its sha256 before it runs. Do not get around the check by hiding a command from it (a wrapper function, another language): pin the dependency. The `pinned-dependencies` job of `ci.yml` fails the pull request otherwise; a warning that reaches `main` lowers the public score at [scorecard.dev](https://scorecard.dev/viewer/?uri=github.com/rafaelpontani/taba). How to fix each warning: [doc/en-US/27-ci-cd.md](../doc/en-US/27-ci-cd.md#pinned-dependencies) (D226).

**Known vulnerabilities (OpenSSF Scorecard), before every pull request to `release` or `main`:** run `.github/scripts/vulnerabilities.sh` (the OSV scanner on every lock file; needs Docker outside Linux) and leave it with no finding. Update the dependency to a fixed version; only when the lock file cannot take one (an SDK kept old on purpose, a dependency with no fixed version) list the advisory, with its reason and a review date, in the `osv-scanner.toml` next to that lock file, never a whole package. The `vulnerabilities` job of `ci.yml` fails the pull request otherwise, and `vulnerabilities.yml` runs the same scan every day on `main` and `release`. How to fix: [doc/en-US/27-ci-cd.md](../doc/en-US/27-ci-cd.md#known-vulnerabilities) (D227).

**Fuzzing (OpenSSF Scorecard):** the decoders that read the bytes of a gateway client before the signature is checked have cargo-fuzz targets in `crates/taba-node/fuzz` (its own workspace, nightly), run by ClusterFuzzLite (`.clusterfuzzlite/`, `fuzzing.yml`: 5 minutes on each pull request, 30 minutes every day on `main`). A new decoder of external input gets its target in the same change; a crash is fixed with a unit test that has the input. How to run: [doc/en-US/27-ci-cd.md](../doc/en-US/27-ci-cd.md#fuzzing) (D228).

A correction to a published final follows the same path (`fix:` → candidate → validation → `main`); there is no direct fix on `main`. Dependabot opens its pull requests against `release` with `ci`/`chore` prefixes, which do not release by themselves.

`main` and `release` are protected by rulesets: pull request required, the `ci.yml` checks required, no force push, no deletion. Version tags (`v*.*.*`) cannot be moved or deleted. Pipeline details: [doc/en-US/27-ci-cd.md](../doc/en-US/27-ci-cd.md).
