---
title: CI/CD and releases
summary: How the repository is validated and published — the GitHub Actions workflows, the order of the release (nothing public before everything is green), automatic versioning (semantic-release, candidates and finals), floating tags by digest, publishing to Docker Hub, GHCR, crates.io and nuget.org, and how anyone verifies that an artifact came out of this pipeline.
type: reference
status: stable
verified-on: 2026-12-31
sources: [.github/workflows, .github/actions/node-binary, .github/actions/rust, .github/rust-toolchain.toml, .github/scripts/set-version.sh, .github/scripts/package-connectors.sh, .github/scripts/pinned-deps.sh, .github/scripts/release-notes.sh, .github/dependabot.yml, .releaserc.json, .github/actions/registry-login, .github/actions/provenance, Dockerfile, Dockerfile.ci, connectors/csharp/Directory.Build.props, connectors/rust/Cargo.toml, SECURITY.md, .clusterfuzzlite, crates/taba-node/fuzz, site/package.json, connectors/examples/run.sh, docker/hub]
---

# CI/CD and releases

> **Mind the name:** "pipeline" here is the **repository's CI/CD** (GitHub Actions), not the path of messages ([10-publishing.md](10-publishing.md), [12-delivery.md](12-delivery.md)). Read first: [24-conventions.md](24-conventions.md) (commits).

## Overview

| Flow | When | What it does |
|---|---|---|
| **CI** (`ci.yml`) | **Pull request** to `main`/`release` (and manual, for a branch without a PR). Not on `push`: with a PR open it would run everything twice | The three builds (server, Rust connector, C# connector) **without a version**, the static test of the Helm chart, the lint of the workflows and the check of pinned dependencies. **Publishes nothing** |
| **Release** (`release.yml`) | **Push** to `main` (finals) or `release` (candidates) | The same builds; if semantic-release finds a version, publishes everything **in the order below**, with the tag created only after everything is green |
| **Scorecard** (`scorecard.yml`) | Push to `main`, weekly and on every protection change | The public OpenSSF Scorecard score (the repository's security practices) |
| **Vulnerabilities** (`vulnerabilities.yml`) | Every day, on `main` and `release` | The known vulnerabilities of the lock files ([below](#known-vulnerabilities)) |
| **Fuzzing** (`fuzzing.yml`) | Pull request to `main`/`release` (5 minutes, what the change reaches) and every day on `main` (30 minutes) | The cargo-fuzz targets of the gateway decoders, with ClusterFuzzLite ([below](#fuzzing)) |
| **CodeQL** (`codeql.yml`) | Push to `main`/`release`, pull request to them and weekly | Static analysis (SAST) of the Rust, C# and workflow code; findings in the Security tab |

The three builds are **reusable workflows** (`workflow_call`), used by CI **and** by the release, with the same logic.

![From pull request to release](../diagrams/img/en-US/ci-cd.svg)

## Branch and tag flow

```
feature/*  ── PR ──▶ ci.yml: build + tests (nothing is published, no tag)
    │
    └──PR──▶ release ── release.yml ──▶ fixed tag  v0.1.0-rc.28        (immutable, never moves)
                │                         floating git: v0.1-rc, v0-rc   (move to the new commit)
                │                         docker:  0.1.0-rc.28 + 0.1-rc, 0-rc, rc  (same digest)
                │
                └──PR──▶ main ── release.yml ──▶ fixed tag  v0.1.0
                           │                       floating git: v0.1, v0
                           │                       docker:  0.1.0 + 0.1, 0, latest  (same digest)
                           └──back-merge──▶ release
```

1. Development enters `release` by PR: each `feat`/`fix`/`perf` commit produces the next candidate, with an image.
2. Once approved, `release` is promoted to `main` by a `release → main` PR, which produces the final.
3. `main` is merged back into `release` so they do not diverge; the next cycle starts there.

## The workflows (`.github/workflows/`)

| File | Does |
|---|---|
| `ci.yml` | Calls `build-server`, `build-connector-rust`, `build-connector-csharp` and the builds of the Java, Node.js, Python, Go (`build-connector-go.yml`), PHP (`build-connector-php.yml`) and Ruby (`build-connector-ruby.yml`) connectors, of the OMB driver (`build-connector-omb.yml`) and of the Terraform provider (`build-connector-terraform.yml`: `connectors/terraform/scripts/test.sh unit`, `lint` and `docs`, [40-terraform.md](40-terraform.md#tests)) and of the Pulumi provider (`build-connector-pulumi.yml`: `connectors/pulumi/scripts/test.sh unit` and `sdks`, [41-pulumi.md](41-pulumi.md#tests)); job `bench` (the plan of `bench/run.sh` and the report tests of the local benchmark; no benchmark runs on GitHub, [38-benchmarks.md](38-benchmarks.md)); `connector-contract` job (`contract-connectors.yml`, only on pull requests to `release`); `gateway-contract` job (`contract-gateway.yml`, only on pull requests to `release`); `gateway-contract-broker` job (`contract-gateway-broker.yml`, only on pull requests to `release`); `helm` job (`deploy/helm/tests/run.sh static`); `rust-audit` job (`cargo audit` on both `Cargo.lock` files: fails on a RustSec advisory); `workflows` job (`actionlint` and `zizmor`, fails from `medium` up); `plans` job (fails when `doc/plans/` has a file: plans never reach `release` or `main`); `pinned-dependencies` job (`.github/scripts/pinned-deps.sh`: the Scorecard check `Pinned-Dependencies` on the pull request, [below](#pinned-dependencies)); `vulnerabilities` job (`.github/scripts/vulnerabilities.sh`: the OSV scanner on every lock file, fails on an open advisory, [below](#known-vulnerabilities)). `docs-site` job (build and checks of the documentation site, [below](#documentation-site)). `concurrency` cancels old runs of the same ref |
| `build-server.yml` | **Server**, on **two native runners** (`amd64` on `ubuntu-latest`, `arm64` on `ubuntu-24.04-arm`): `cargo fmt --all --check` and `clippy -D warnings` **only on x86_64**, `cargo test --workspace --locked`, the **static musl binary** (`node-binary` action) uploaded as the `taba-node-<arch>` artifact |
| `build-connector-rust.yml` | **Rust connector** (`connectors/rust` workspace), on both runners: `fmt`, `clippy`, `test`, `cargo package --workspace` (what crates.io would receive), `cargo build --release -p taba-cli` (musl); `taba-cli-<arch>` artifact. Job `cli-binaries`: the tests and `taba-cli` for Windows and macOS, x64 and arm64, each on a runner of its own system (the Intel macOS one is built on ARM64 and tested through Rosetta); `cli-<target>` artifacts, for the Release. Job `cli-packages`: the `.deb` and `.rpm` (amd64 and arm64), the amd64 ones installed on Debian and Fedora; `cli-packages` artifact, for the Release (D392). Job `cli-installers`: the `.msi` for Windows (x64 and arm64), the x64 one installed and removed on the runner; `cli-installers` artifact, for the Release (D393) |
| `contract-gateway.yml` | **Contract tests of the SQS and SNS gateway**: two jobs. `emulator` runs `connectors/gateway-contract/run.sh --target emulator` (the scenarios of `scenarios/aws/` on ElasticMQ and moto: it is what shows that the tests are right). `taba` builds the server image from the commit, starts one node with `gateway.sqs` and `gateway.sns` on and runs `connectors/gateway-contract/run.sh` (the native AWS SDK of six languages, each in a current and an older version, then each language reading what the previous one sent; [39-gateway.md](39-gateway.md)). Called by `ci.yml` on pull requests to `release`, or by hand. Publishes nothing |
| `contract-gateway-broker.yml` | **Contract tests of the broker gateways (AMQP 0-9-1 and Kafka)**: four jobs. `reference` runs `connectors/gateway-contract-broker/run.sh --target reference` (the scenarios of `scenarios/amqp/reference/` on RabbitMQ 3.13 and 4.4: it is what shows that the tests are right). `taba` builds the server image from the commit, starts one node with `gateway.amqp` on and runs `connectors/gateway-contract-broker/run.sh` (the native clients of six languages, with their variants, then each language reading what the previous one published; [39-gateway.md](39-gateway.md#tests)). `kafka-reference` and `kafka-taba` do the same with `--protocol kafka`: the Kafka clients of six languages on Apache Kafka 3.9 and 4.1, and on a node with `gateway.kafka` on. Called by `ci.yml` on pull requests to `release`, or by hand. Publishes nothing |
| `contract-connectors.yml` | **Contract tests of the eight connectors** against a real node: builds the server image from the commit, starts one node (the one-node profile) and runs `connectors/contract/run.sh` (each connector in the container of its oldest runtime, then the eight reading each other's messages; [21-connectors.md](21-connectors.md#the-contract-tests)). Then, against the same image, the acceptance tests of the Terraform provider with Terraform and OpenTofu (`connectors/terraform/scripts/test.sh acc`) and of the Pulumi provider with TypeScript and Python (`connectors/pulumi/scripts/test.sh acc`), and the programs of the tutorials (`connectors/examples/run.sh`). Called by `ci.yml` on pull requests to `release`, or by hand. Publishes nothing |
| `build-connector-csharp.yml` | **C# connector**: SDKs 6.0 and 8.0, `dotnet test` (without `TABA_URL`, the integration tests are **skipped**), `dotnet pack` of the **three packages** with the commit and the Release link; `nuget-packages` artifact (`.nupkg` and `.snupkg`) |
| `chaos.yml` | Every night (and by hand): a sweep of 200 seeds of the chaos run (`tests/chaos.rs`, [37-guarantees.md](37-guarantees.md)), a different range each day. Outside the required checks; a failing seed is printed in the log |
| `maven-cache.yml` | Fills the **Maven caches on `main`** by calling `build-connector-java`, `build-connector-omb`, `contract-gateway` and `contract-gateway-broker` (the same cache keys): every Monday, on a push to `main` that changes a `pom` or a `drivers/run.sh`, and by hand. A pull request only restores the caches of its branch, of its base and of `main`, and those jobs only run on pull requests ([KI-040](36f-known-issues.md#ki-040-the-java-drivers-of-the-gateway-contract-that-do-not-find-the-maven-dependency-plugin)) |
| `release.yml` | The release (below) |
| `scorecard.yml` | `ossf/scorecard-action`; the result goes to the Security tab and to the README badge |
| `vulnerabilities.yml` | `.github/scripts/vulnerabilities.sh` every day on `main` and `release`: an advisory published after the merge fails the run (GitHub notifies it) before the next Scorecard scan |
| `registry-descriptions.yml` | **Registry descriptions**: on a push to `main` that changes `docker/hub/` (and by hand), writes the short description and the overview of `rafaelpontani/taba` and `rafaelpontani/taba-cli` on Docker Hub from `docker/hub/taba.md` and `docker/hub/taba-cli.md` (D348) |
| `fuzzing.yml` | ClusterFuzzLite (`.clusterfuzzlite/`): builds the targets of `crates/taba-node/fuzz` with AddressSanitizer and fuzzes them; `code-change` on pull requests, `batch` every day on `main` ([below](#fuzzing)) |
| `docs-site.yml` | **Documentation site**: on a push to `main` that changes what the site is built from, and by hand, builds `site/` and publishes it to GitHub Pages ([below](#documentation-site)) |
| `codeql.yml` | CodeQL for `rust`, `csharp` and `actions`, all with `build-mode: none` (independent of the build toolchains); test code (`tests.rs`, `tests/`, `testing/`) is left out by `.github/codeql/codeql-config.yml`, because its panic messages print fake tokens that the `cleartext-logging` query reports as secrets |

The builds' `version` input is **empty** when there is no release; with a version, `set-version.sh` writes it to the files **only inside the build, without committing**. Every build exports `TABA_GIT_SHA`: `taba --version` and `taba-cli --version` show the commit.

**The Maven repository is cached** in the jobs that run Maven on pull requests: the Java connector (`build-connector-java.yml`, one cache per JDK), the OMB driver (`build-connector-omb.yml` and the OMB steps of `contract-connectors.yml`) and the Java drivers of the gateway contracts (both jobs of `contract-gateway.yml` and of `contract-gateway-broker.yml`). `actions/cache` keeps `${{ runner.temp }}/m2`, with a key from the hash of the `pom*.xml` files (and of `drivers/run.sh`, where the SDK versions are), and the variable `TABA_M2_DIR` makes the scripts mount that folder as the Maven local repository instead of their Docker volumes (without it, a local run is the same as before). The cache is restored at the start of the job (`actions/cache/restore`) and saved at its end **even when the job fails** (`actions/cache/save` with `if: always()`): a failed run saves under the key followed by `-partial-<run>-<attempt>`, which the next run restores first and completes, and only a run that passes saves the exact key, which is not saved again while it exists. Without this, a first run with a new key that failed with 429 saved nothing, and every following run started again from nothing. Maven Central answers `429 Too Many Requests` to the GitHub runners when every job downloads everything again ([KI-040](36f-known-issues.md#ki-040-the-java-drivers-of-the-gateway-contract-that-do-not-find-the-maven-dependency-plugin)). The caches a pull request saves serve only that pull request: the shared ones are filled on `main` by `maven-cache.yml` (table above), and the OMB steps of `contract-connectors.yml` also accept the cache of the OMB build. `release.yml` does not use the cache: what is published is always built from a clean download. Its `Connector packages` job (and the same job of `ci.yml`) downloads instead from Google's mirror of Maven Central, which does not answer 429 to the runners: `.github/maven/settings.xml`, mounted by `package-connectors.sh` and `connectors/omb/lib.sh` when `TABA_MAVEN_SETTINGS` points to it ([D248](30-decisions.md#release-builds-download-maven-from-a-mirror-of-maven-central-d248)).

## The release (`release.yml`)

Principle: **nothing public before everything is green, and everything public points to the same commit** (`github.sha`). `concurrency: release-<ref>` without cancellation: a new push waits for the previous one to finish.

| # | Job | What it does |
|---|---|---|
| 1 | `plan` | semantic-release in **dry-run** computes the version. Without a version, only the builds run. Computes the Docker tags and the floating git tags (the new version enters the comparison, because its tag does not exist yet) |
| 2 | `server`, `connector-rust`, `connector-csharp` | Build and **test with the version**. Run on every push, even without a version |
| 3 | `chart` | `set-version.sh` writes the exact `version` and `appVersion` to `Chart.yaml`; `run.sh static`; `helm package` |
| 3 | `connector-packages` | `package-connectors.sh` builds the installable file of the Node.js (`.tgz`), Python (`.whl`), Ruby (`.gem`), Java (`.jar`) and PHP (`.zip`) connectors, each in the container of a current runtime, with the version of its own manifest. The same script runs in `ci.yml` (job `connector-packages`), so a broken package is found on the pull request |
| 3 | `terraform-provider` | `connectors/terraform/scripts/package.sh` builds the files the Terraform and OpenTofu registries read: one zip per platform (13), the `_manifest.json` and the `_SHA256SUMS`, reproducible ([40-terraform.md](40-terraform.md#publication)) The job `pulumi-provider` does the same for the Pulumi provider (`connectors/pulumi/scripts/package.sh`: the plugin of six platforms, the npm package, the wheel and sdist, the NuGet package, the Go SDK module and a `SHA256SUMS`, [41-pulumi.md](41-pulumi.md#publication)) |
| 4 | `images` | Builds `taba` and `taba-cli` (the two targets of `Dockerfile.ci`) for `linux/amd64` and `linux/arm64`, **compiling nothing**, with SLSA provenance (`mode=max`), SBOM and OCI labels (`revision` = commit). Pushes **only by digest, without a tag**, to Docker Hub and GHCR; attests (`attest-build-provenance`) and signs (cosign keyless) each digest |
| 5 | `validate` | Runs `docker/validate.sh --no-build` on the images just pushed by digest (retagged on the runner as the `taba:local` and `taba-cli:local` of `docker-compose.dev.yml`, so nothing is built): the three-node Compose from scratch, one node taken down with `kill`, another leaving with a drain, no confirmed message lost (queue and three-partition stream) and the S3 backup restored from SeaweedFS (≈ 5 min). If it fails, `tag` does not run and nothing is public: the digests stay untagged on the registries (D365) |
| 6 | `tag` | (needs `connector-packages`, `terraform-provider`, `pulumi-provider` and `validate` too, because the tag cannot be undone) Only now semantic-release creates the **tag** on `github.sha` and the **GitHub Release as a draft**. Fails if the version is not the planned one or if the tag does not point to the commit |
| 7 | `release-assets` | Binaries (with the architecture in the name; `taba-cli` also for Windows and macOS, D391), the `.deb`, `.rpm` and `.msi` of `taba-cli` (D392, D393), `.nupkg`, `.snupkg`, the chart `.tgz`, the files of `connector-packages` , of `terraform-provider` and of `pulumi-provider` and `SHA256SUMS`, all attested, on the draft, plus `taba-<version>.intoto.jsonl` (the provenance bundle as a Release file, which the OpenSSF Scorecard recognizes) |
| 8 | `crates`, `nuget`, `npm`, `pypi`, `rubygems`, `maven-central`, `go-module`, `chart-publish` | crates.io, nuget.org, npm, PyPI and RubyGems (`taba-client`) by **Trusted Publishing** (OIDC); Maven Central by a token of the Central Portal and a GPG signature; the Go module by a tag; the chart at `oci://ghcr.io/rafaelpontani/charts`, attested and signed |
| 9 | `finalize` | Writes the version's highlights at the top of the Release ([below](#release-notes)) and takes it out of draft: `--prerelease` on candidates, `--latest` only on the highest final |
| 10 | `floating` | Creates the Docker tags (exact and floating) with `docker buildx imagetools create` **pointing to the digest** (no rebuild) and moves the floating git tags |
| 11 | `verify` | Checks from the outside: every git tag points to the commit; every Docker tag, on both registries, is the same digest, with the right `revision` label; `cosign verify` and `gh attestation verify` pass; the Release `SHA256SUMS` matches |
| 12 | `terraform-registry` | Only with the variable `TERRAFORM_PROVIDER_REPO` (after `floating`, in the `release` environment): signs the `SHA256SUMS` of the provider with `TERRAFORM_GPG_PRIVATE_KEY`, runs `verify-release.sh` against the `taba:<version>` image just published (sums, signature, installation with Terraform and OpenTofu, apply, empty plan, destroy) and only then `mirror.sh` pushes the source, the tag and the Release to the mirror ([below](#terraform-provider)) |
| 13 | `pulumi-verify`, `pulumi-mirror`, `pulumi-npm`, `pulumi-pypi`, `pulumi-nuget` | After `floating`, only when one of the variables below exists. `pulumi-verify` installs the files of `pulumi-provider` as a user gets them (the plugin from the archive, the npm package and the wheel) and runs `up`, an empty `preview` and `destroy` against the `taba:<version>` image just published; only if it passes does each destination run, in the `release` environment: `pulumi-mirror` (`PULUMI_PROVIDER_REPO`) pushes the Go SDK, the schema, the tags and the Release with the plugin archives to the mirror; `pulumi-npm` (`PULUMI_NPM=true`), `pulumi-pypi` (`PULUMI_PYPI=true`) and `pulumi-nuget` (`PULUMI_NUGET_USER`) publish by Trusted Publishing. Each skips a version that already exists ([below](#pulumi-provider)) |

If the branch moves between `plan` and `tag`, semantic-release refuses ("local branch behind remote"), the `tag` job fails and the next run, already queued, releases the new commit. Nothing public is left behind: the images have no tag yet.

`workflow_dispatch` (on `main` or `release`) with `dry_run` (default `true`) runs up to the image build **without pushing** and stops before `validate` and `tag` (without the images on the registries there is nothing to validate): it is the rehearsal of a release.

**Limit: a release waits for a macOS runner.** The `taba-cli` binaries of macOS are built on `macos-latest`, and GitHub has few of these machines at times: a job that gets none fails after about 20 minutes with "The job was not acquired by Runner of type hosted". It happens before the `tag` job, so nothing is published: run the failed jobs again.

### Two images, one CI Dockerfile

| File | What for |
|---|---|
| `Dockerfile` (root) | **Builds everything inside the container** (`rust:1-alpine`, static musl build; both bases **pinned by digest**, as in `connectors/rust/cli/Dockerfile`) and produces the final image on Alpine. It is what **anyone uses** for `docker build -t taba .` or `docker compose -f docker-compose.yml -f docker-compose.dev.yml up --build` |
| `Dockerfile.ci` | **Does not compile**: one target per image (`taba` copies `dist/taba-${TARGETARCH}`, `taba-cli` copies `dist/taba-cli-${TARGETARCH}`), binaries already built with the runner's cache. Both start from the same `base` stage, with `alpine:3` **pinned by digest** in a single place |

**Keeping versions current without editing a SHA by hand:** GitHub does not accept a variable in `uses:`, so each action is pinned by SHA where it is used. The repeated ones (registry login, attestation and signature) live in the local actions `.github/actions/registry-login` and `.github/actions/provenance`, and Dependabot updates every occurrence in one grouped PR. The base digest only exists in `Dockerfile.ci`; its update comes as `fix` and produces a new version (`rc` on `release`), so the published image gets the base's security fixes without waiting for a feature. The `apk` packages are always the latest at build time. Dependabot waits 7 days (`cooldown`) before proposing a freshly published version.

**The Rust version of the workflows** is written only in `.github/rust-toolchain.toml`, an exact version that the local action `.github/actions/rust` installs in every job that compiles. Dependabot proposes the new ones (`ci`, no version published): a lint that a new Rust adds to clippy fails that pull request, and not a release that had already passed (D394). The file is not at the root, so a local build keeps the toolchain of the developer; to repeat what CI does, `rustup toolchain install <version> -c clippy,rustfmt` and `cargo +<version> clippy …`. The Rust of the images built locally is the one of the base image of each `Dockerfile`, and the nightly of the fuzzing is in `.clusterfuzzlite/Dockerfile`.

The final image: **Alpine**, with only the binary and the CA certificates, **unprivileged user** (`taba`, uid 10001), `VOLUME /var/lib/taba`, `EXPOSE 8080 8081 9090`, `ENTRYPOINT ["taba"]`.

## Versioning (semantic-release)

Configured in `.releaserc.json`: `branches: ["main", {"name": "release", "prerelease": "rc"}]`, `tagFormat: "v${version}"`, preset `conventionalcommits`, rule **`breaking → minor`** (while the project is in `0.x`, a breaking change does **not** jump to `1.0.0`) and `draftRelease: true` (the Release is born as a draft and only `finalize` publishes it).

| Branch | Produces | Example |
|---|---|---|
| `release` | **Candidates** (`rc` pre-release) | `v0.1.0-rc.1`, `rc.2`… |
| `main` | **Final versions** | `v0.1.0`, `v0.1.1`… |

**Which commit produces a version:**

| Commit | Result |
|---|---|
| `feat:`, `fix:`, `perf:` | New version (`rc.N` on `release`, final on `main`) |
| `feat!:`, `BREAKING CHANGE:` | Counts as **minor** (rule `breaking → minor`) |
| `docs:`, `chore:`, `ci:`, `refactor:`, `test:` | **No** version (only the builds run) |

**One version for the whole repository:** server, Rust, C#, Node.js and Python connectors and the chart move on the **same tag**. `set-version.sh X.Y.Z[-rc.N]` adjusts the server's `Cargo.toml` and `Cargo.lock`, those of the Rust connectors (and `taba-cli`'s `taba-client = "=X"` dependency), the `<Version>` of the `.csproj` files, the `version` of `connectors/node/package.json`, the `VERSION` of `connectors/python/taba/_version.py` (in the PEP 440 form, `X.Y.ZrcN`) and the `version`/`appVersion` of `Chart.yaml`. In the repository the files stay at `0.1.0`.

**Bootstrap:** semantic-release starts at `1.0.0` without a previous tag. To start at `0.1.0`, the repository needs a **stable seed tag** `v0.0.0` on the **first commit of the repository** (`git rev-list --max-parents=0 HEAD`), which is on both branches; without it, the `plan` job stops the release. **Leaving `0.x`**: remove the `breaking → minor` rule.

### Docker tags and floating tags

Only the **fixed** tag (`vX.Y.Z`, `vX.Y.Z-rc.N`) is immutable. The floating ones are pointers and each one **only advances** if the published version is the highest in its scope and its family (candidate or final):

| Published version | Docker tags | Floating git tags |
|---|---|---|
| `0.1.0-rc.2` | `0.1.0-rc.2`, `0.1-rc`, `0-rc`, `rc` | `v0.1-rc`, `v0-rc` |
| `0.1.0` | `0.1.0`, `0.1`, `0`, `latest` | `v0.1`, `v0` |

- A `0.1.5` hotfix published after `0.2.0` moves `0.1`/`v0.1`, but **not** `0`, `v0` or `latest`.
- Candidates and finals do not mix: an `rc` never moves `0.1`/`latest`; a final never moves `0.1-rc`.
- In `0.x` semver allows breaking at every minor: **`0.1` and `v0.1` are the safe pointers**; `0` and `v0` may jump to an incompatible `0.2`.
- Every Docker tag of a version is the **same digest** (created by `imagetools create`, not by a new build): the digest's provenance and signature hold for all of them.

## Release notes

The text at the top of each Release is the section of its version on the [What's new](54-whats-new.md) page, written in the change, not taken from the commits (D368). semantic-release's list of commits stays below it, under **Changelog**.

| When | What to do |
|---|---|
| A pull request with `fix:` or `perf:` to `release` | Add what it brings under `## Next version` of [54-whats-new.md](54-whats-new.md) and `## Próxima versão` of [54-novidades.md](../pt-BR/54-novidades.md): a `### headline` and a few bullets on what the user gains, with links to the technical documents. Each candidate's Release shows this section |
| The "Release vX.Y.Z" pull request (`release` → `main`) | Move the text to `## vX.Y.Z (YYYY-MM-DD)` in both files and leave `_Nothing yet._` / `_Nada ainda._` under "Next version". The `release-notes` job of `ci.yml` fails the pull request if the title is not `Release vX.Y.Z`, if a file has no section for the version or if "Next version" still has text. A promotion to `main` with no `feat`, `fix`, `perf` or breaking commit publishes no version and may have any title; one that has them and is not titled `Release vX.Y.Z` fails |
| `finalize` | `.github/scripts/release-notes.sh <version>` prints the section (the final's own, or "Next version" for a candidate) without its heading, with the links to other documents made absolute at the version's tag; the job writes it above the list of commits with `gh release edit` before taking the Release out of draft. With no section it keeps only the list and warns. A rerun does not write it twice |

The Release is in English only; the pt-BR page links from it. The voice is promotional but faithful: what is written exists in that version, is tested, and links to where it is described. A version that only fixed bugs or updated dependencies can leave "Next version" empty in its candidates, but a final always has its section (one line is enough).

## Publishing and metadata

| Destination | What | How | Turned on when |
|---|---|---|---|
| Docker Hub | `rafaelpontani/taba`, `rafaelpontani/taba-cli` | Secrets `DOCKERHUB_USERNAME` and `DOCKERHUB_TOKEN` (scope **Read, Write, Delete**: with Read & Write the images are pushed but `registry-descriptions.yml` cannot change the descriptions) | Always |
| GHCR | `ghcr.io/rafaelpontani/taba`, `taba-cli` and `charts/taba` | `GITHUB_TOKEN` (`packages: write`) | Always |
| GitHub Release | Binaries, packages (including the files of the connectors without a registry, D70.3, and the jar of the OMB driver, D243), chart, `SHA256SUMS` | `GITHUB_TOKEN` | Always |
| crates.io | `taba-client`, then `taba-cli` | Trusted Publishing (`rust-lang/crates-io-auth-action`); the first publish of each crate uses the `CARGO_REGISTRY_TOKEN` secret | Variable `PUBLISH_CRATES=true` |
| nuget.org | `Taba.Client`, `.Abstractions`, `.Extensions.DependencyInjection` (+ `.snupkg`) | Trusted Publishing (`NuGet/login`) | Variable `NUGET_USER` (the account that owns the policy) |
| npm | `taba-client` (the Node.js connector, with the release version; a candidate goes to the `next` dist-tag) | Trusted Publishing (`npm publish` over OIDC, D229) | Variable `CONNECTOR_NPM=true` |
| PyPI | `taba-client` (the Python connector, with the release version in the PEP 440 form; a candidate is `0.3.9rc1`, which `pip` only installs with `--pre`) | Trusted Publishing (`pypa/gh-action-pypi-publish`, `skip-existing`, D230) | Variable `CONNECTOR_PYPI=true` |
| RubyGems | `taba-client` (the Ruby connector, with the release version in the RubyGems form; a candidate is `0.3.9.rc1`, which `gem` only installs with `--pre`) | Trusted Publishing: the job exchanges its OIDC token for an API key of 15 minutes with `curl` and runs `gem push`; a version already on RubyGems is skipped (D232) | Variable `CONNECTOR_RUBYGEMS=true`; `RUBYGEMS_OWNER` (the numeric id of the account) for the first push from a pending publisher |
| Maven Central | `io.github.rafaelpontani:taba-client` (the Java connector, with the release version as it is: Maven sorts `0.3.9-rc.1` before `0.3.9`) | No Trusted Publishing: a user token of the Central Portal (secrets `MAVEN_CENTRAL_USERNAME`, `MAVEN_CENTRAL_PASSWORD`) and a GPG key of its own (`MAVEN_GPG_PRIVATE_KEY`, `MAVEN_GPG_PASSPHRASE`). The job signs the jar, the sources and javadoc jars and the pom, adds `.md5` and `.sha1`, uploads the bundle to the Portal API (`publishingType=AUTOMATIC`) and waits for the validation; a version already on Maven Central is skipped (D242) | Variable `CONNECTOR_MAVEN=true` |
| Go module proxy | `github.com/rafaelpontani/taba/connectors/go` (the Go connector): the tag `connectors/go/v<version>` on the release commit, then the proxy is asked for it, which lists it on pkg.go.dev | Nothing to upload: the job creates the tag with the `GITHUB_TOKEN` (D231) | Variable `CONNECTOR_GO=true` |
| Terraform Registry, OpenTofu Registry | `rafaelpontani/taba` (provider) | The mirror repository `rafaelpontani/terraform-provider-taba` (D211): `TERRAFORM_MIRROR_TOKEN` pushes, the registries read its signed Releases | Variable `TERRAFORM_PROVIDER_REPO` |
| npm, PyPI, nuget.org, Pulumi plugin | `pulumi-taba`, `pulumi-taba`, `Taba.Pulumi`; the plugin archives and the Go SDK in the mirror `rafaelpontani/pulumi-taba` (D212, D213) | Trusted Publishing on npm, PyPI and nuget.org; `PULUMI_MIRROR_TOKEN` pushes to the mirror | Variables `PULUMI_NPM`, `PULUMI_PYPI`, `PULUMI_NUGET_USER`, `PULUMI_PROVIDER_REPO` (each turns on its own destination) |

nuget.org and crates.io **do not allow deleting a published version**; both jobs are idempotent (they skip a version that already exists) and candidates go out as semver pre-releases, which `cargo add`/`dotnet add` do not pick unless asked. The publishing jobs run in the **`release`** environment (restrict it to the `main` and `release` branches; manual approval of finals is optional).

**Package metadata:**

- **NuGet** (`connectors/csharp/Directory.Build.props`): `RepositoryUrl`, `PackageProjectUrl`, `PackageReadmeFile`, deterministic build, SourceLink, `.snupkg`; the build passes `RepositoryCommit` (becomes `<repository commit>` in the `.nuspec`) and `PackageReleaseNotes` (the Release link).
- **Cargo** (`connectors/rust/*/Cargo.toml`): `repository`, `homepage`, `readme`, `keywords`, `categories`; `cargo publish` records the commit in `.cargo_vcs_info.json`. Because `set-version.sh` changes files, publishing uses `--allow-dirty` and the file says `"dirty": true`; the verifiable link is Trusted Publishing, which crates.io shows with the link to the run.
- **Images**: labels `org.opencontainers.image.{source,url,revision,version,created,licenses}`.

## Trust: how to verify an artifact

Anyone can check, without trusting the repository's word, that an artifact came out of this workflow and from which commit:

```bash
gh attestation verify oci://ghcr.io/rafaelpontani/taba:0.1.0 -R rafaelpontani/taba
cosign verify ghcr.io/rafaelpontani/taba:0.1.0 \
  --certificate-identity-regexp '^https://github.com/rafaelpontani/taba/.github/workflows/release.yml@refs/heads/(main|release)$' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
gh release download v0.1.0 -R rafaelpontani/taba && sha256sum -c SHA256SUMS
gh attestation verify taba-0.1.0-x86_64-unknown-linux-musl -R rafaelpontani/taba
```

> **Private repository:** GitHub attestations require a public repository (or GitHub Enterprise Cloud), and a signature from a private repository would point to a workflow nobody can see. While the repository is private, `plan` sets `signed=false`: attestations, cosign signatures and Scorecard are skipped (`verify` says so in the summary) and the rest of the pipeline (the order, the single digest, the tags and the package metadata) stays the same. Once the repository is made public, they turn on by themselves.

What backs this trust:

- **Actions pinned by SHA** (with the version comment) and updated by Dependabot (`.github/dependabot.yml`: actions, the Rust of the workflows, cargo in both workspaces, nuget and the Docker bases; the PRs go to `release` with a `ci`/`chore` prefix, which produces no version).
- **Minimal permissions:** `permissions: {}` at the top and each job asks only for what it uses; `checkout` with `persist-credentials: false`.
- **No long-lived secrets** for crates.io and nuget.org (OIDC); keyless signatures in Sigstore's public log (Rekor).
- **Workflow lint** (`actionlint`, `zizmor`), **dependency audit** (`cargo audit`), **pinned dependencies** ([below](#pinned-dependencies)) and **CodeQL** on every PR, and the public **OpenSSF Scorecard**.
- [SECURITY.md](../../SECURITY.md): how to report a vulnerability and which versions get fixes.

### Pinned dependencies

The OpenSSF Scorecard check `Pinned-Dependencies` lowers the public score for every dependency that a Dockerfile, a workflow or a shell script downloads without a hash (D226). The job `pinned-dependencies` of `ci.yml` runs the same check on the pull request and fails on any warning, so a change that would lower the score of `main` does not get there. Locally, before opening a pull request to `release` or `main`:

```bash
.github/scripts/pinned-deps.sh   # curl, tar, sha256sum; outside Linux, Docker as well
```

It downloads the Scorecard binary of a fixed version (checked by its sha256) and scans what git would commit (tracked files and new ones that are not ignored). How to fix each kind of warning:

| Warning | Fix |
|---|---|
| `containerImage not pinned by hash` | `FROM image:tag@sha256:<digest>` (the tag stays for reading; `docker buildx imagetools inspect image:tag` gives the digest). The folder goes into the `docker` ecosystem of `.github/dependabot.yml` (`chore` when nothing published is built from it) |
| `GitHubAction not pinned by hash` | `uses: owner/action@<commit sha> # vX.Y.Z` |
| `npmCommand not pinned by hash` | `npm ci` with a committed `package-lock.json`, never `npm install` or `npm i <package>` (examples: `connectors/gateway-contract/drivers/node/sdk-*`, `connectors/pulumi/scripts/pins/nodejs`) |
| `pipCommand not pinned by hash` | `pip install --require-hashes -r <file>` with a requirements file generated by `pip-compile --generate-hashes` (examples: `connectors/gateway-contract/drivers/python/requirements-*.txt`, `connectors/pulumi/scripts/pins/requirements-build.txt`) |
| `downloadThenRun` / `pipeCommand` | Do not pipe a download into a shell; download a fixed version and check its sha256 before running it |

The commands that regenerate the locks are in the READMEs next to them ([gateway contract](../../connectors/gateway-contract/README.md#pinned-dependencies), [Pulumi pins](../../connectors/pulumi/scripts/pins/README.md)). The `Info: Possibly incomplete results: error parsing shell code` lines do not lower the score: they are `bash -c "..."` strings with `$(...)` that the parser of the Scorecard does not read.

### Known vulnerabilities

The OpenSSF Scorecard check `Vulnerabilities` runs the OSV scanner on every lock file of `main` (both `Cargo.lock`, the `go.mod` of the Terraform and Pulumi providers and of the Pulumi Go SDK, the requirements and `package-lock.json` files of the gateway contract drivers and of the Pulumi pins) and lowers the score for each open advisory. The fix is to update the dependency to a fixed version, in the same lock file and with the same regeneration commands as above; for the Go SDK of Pulumi, which `generate.sh` rebuilds on every run, the fixed versions are floors in `SDK_FLOORS` of [`connectors/pulumi/scripts/generate.sh`](../../connectors/pulumi/scripts/generate.sh). An advisory with no fix that the lock file can take is ignored by an `osv-scanner.toml` next to that lock file (the scanner reads the one in the folder of the lock file), one entry per advisory, with the reason and a review date (`ignoreUntil`) (D227). Today there are four: the variants `old` of the Python and Node gateway contract drivers (SDKs from before the switch from the Query protocol, which ask for `urllib3`, `@smithy/config-resolver`, `fast-xml-parser` and `uuid` of lines with no fix), the Pulumi provider (`golang.org/x/crypto/openpgp`, imported by `pulumi-terraform-bridge`, with no fixed version, and `otlptrace`) and its Go SDK (`otlptrace`: GHSA-fjhj-hvgg-j937 lists the module with no fixed version, although the affected code left it in 1.3.0). The one of the Go SDK is copied from `scripts/pins/go/` by `generate.sh`. The job `vulnerabilities` of `ci.yml` runs the scan on every pull request and fails on any open advisory; `vulnerabilities.yml` runs it every day on `main` and `release`, because an advisory published after the merge lowers the score with no change to the repository (the job `rust-audit` already existed, and the RustSec advisories of November 2026 reached `main` that way). Locally, before the pull request (needs Docker outside Linux):

```
.github/scripts/vulnerabilities.sh
```

The script downloads the OSV scanner of a fixed version, checks its sha256 and scans a copy of what git would commit (not `target/` or `node_modules/`). It runs with `--no-resolve`: the `pom.xml` of the OMB driver depends on the Java connector of the repository, which is not in Maven Central under that version, and its transitive resolution would fail the whole scan; the lock files are read as they are.

### Fuzzing

The OpenSSF Scorecard check `Fuzzing` looks for a fuzzer integration; the repository has ClusterFuzzLite (`.clusterfuzzlite/`: `project.yaml`, a `Dockerfile` on the OSS-Fuzz Rust builder pinned by digest, and `build.sh`). The targets are a cargo-fuzz crate, [`crates/taba-node/fuzz`](../../crates/taba-node/fuzz) (its own workspace, outside `cargo test` and `cargo clippy` of the server), one per decoder that reads the bytes of a client before the signature or the content is checked: `gateway_sqs_query` and `gateway_sns_query` (the forms of the Query protocol), `gateway_sqs_json` (the JSON protocol), `gateway_sigv4` (the `Authorization` header, `X-Amz-Date` and the percent-decoding), `gateway_names` (receipt handles, queue and topic names, subscription ARNs) and `gateway_amqp` (the frames, methods and content headers of AMQP 0-9-1 and the PLAIN and AMQPLAIN responses, read before the token is checked), and `stream_batch` (the RecordBatch v2 bytes of a stream publication or a replica's fetch: the header, the CRC and every record with its headers, [53](53-streams.md#storage)). A target only calls the function: any panic, overflow or memory error is a crash (D228). `fuzzing.yml` fuzzes on every pull request to `main`/`release` for 5 minutes, only the targets the change reaches (`code-change`), and every day on `main` every target for 30 minutes (`batch`); a crash fails the run and the log has the input that reproduces it. The corpus is not kept between runs (there is no storage repository), and the workflow is outside the required checks. Locally (nightly and cargo-fuzz):

```
cd crates/taba-node
cargo +nightly fuzz run gateway_sqs_query -- -max_total_time=60
```

The same build as CI, in Docker: `docker build -t taba-cflite -f .clusterfuzzlite/Dockerfile .` and then `docker run --rm -e SANITIZER=address -e FUZZING_LANGUAGE=rust taba-cflite compile`. A crash is fixed in the decoder with a unit test that has the input, next to its module; a new decoder of external input gets its target in the same change. `crates/taba-node/fuzz/Cargo.lock` is one more lock file that the OSV scanner reads ([above](#known-vulnerabilities)).

### Repository configuration (outside the code)

| Where | What |
|---|---|
| Branch rulesets (`main`, `release`) | PR required, the `ci.yml` checks, no force-push, no deletion |
| Tag ruleset (`v*.*.*`) | Only GitHub Actions creates; nobody updates or deletes. The floating ones (`v0`, `v0.1`, `v0.1-rc`) do not match the pattern and can move |
| Pages | Source: GitHub Actions; the `github-pages` environment restricted to `main` ([Documentation site](#documentation-site)) |
| Releases | **Immutable Releases** on: once published, neither the tag nor the assets change |
| `release` environment | Restricted to the `main` and `release` branches; holds the Docker Hub secrets and those of the Terraform provider (`TERRAFORM_GPG_PRIVATE_KEY`, `TERRAFORM_GPG_PASSPHRASE`, `TERRAFORM_MIRROR_TOKEN`) the token of the Pulumi mirror (`PULUMI_MIRROR_TOKEN`) and those of Maven Central (`MAVEN_CENTRAL_USERNAME`, `MAVEN_CENTRAL_PASSWORD`, `MAVEN_GPG_PRIVATE_KEY`, `MAVEN_GPG_PASSPHRASE`) |
| Variables | `PUBLISH_CRATES`, `NUGET_USER`, `DOCKERHUB_NAMESPACE` (default `rafaelpontani`), `TERRAFORM_PROVIDER_REPO`, `PULUMI_PROVIDER_REPO`, `PULUMI_NPM`, `PULUMI_PYPI`, `PULUMI_NUGET_USER`, `CONNECTOR_NPM`, `CONNECTOR_PYPI`, `CONNECTOR_RUBYGEMS`, `RUBYGEMS_OWNER`, `CONNECTOR_MAVEN`, `CONNECTOR_GO` |
| crates.io / nuget.org / npm / PyPI / RubyGems | The trusted publisher: repository `rafaelpontani/taba`, workflow `release.yml`, environment `release` |
| Maven Central | The account of the [Central Portal](https://central.sonatype.com) signed in with GitHub, which verifies the namespace `io.github.rafaelpontani` by itself; a user token (View Account → Generate User Token); a GPG key (RSA 4096, signing only) whose public key is on `keyserver.ubuntu.com` and `keys.openpgp.org` |

### Documentation site

The documentation site ([rafaelpontani.github.io/taba](https://rafaelpontani.github.io/taba/), [24-conventions.md](24-conventions.md#documentation-site)) is built on every pull request and published only from `main` (D269).

- **Pull request:** the `docs-site` job of `ci.yml` runs `npm ci`, `npm run build` (VitePress fails on a page that does not exist, a menu that names no page or a template error), `npm run check` (the anchors and images of the build) and `npm run check-examples` (the tutorials show the example programs as they are) in `site/`. The programs themselves run in `connector-contract` (`connectors/examples/run.sh`, the five tutorials in curl and the eight connectors, on the node image of the contract tests).
- **Publication:** `docs-site.yml`, on a push to `main` that changes `doc/`, `openapi/`, `site/` or the example programs, and by hand: the same build, `actions/upload-pages-artifact` and `actions/deploy-pages`, with `pages: write` and `id-token: write` only in the deploy job, environment `github-pages` and `concurrency` group `pages` (no cancellation halfway).
- **Dependencies:** `site/package.json` with exact versions and `site/package-lock.json` (`npm ci`), updated by Dependabot (`npm` in `/site`, `chore`); the lock file is scanned by `vulnerabilities.sh` like the others.
- **What the maintainer does once (not an agent):** Settings → Pages → Source: **GitHub Actions**; restrict the `github-pages` environment to the `main` branch; put the site's URL in the repository's "About" (website). Until Pages is on, `docs-site.yml` fails at the deploy step.

### Terraform provider

The provider is packaged with every version and, since `v0.3.8-rc.3`, published on the registries through the mirror (D211, [40-terraform.md](40-terraform.md#publication)). The maintainer set it up once, with the steps below (kept to redo them: a new key, a new token, another repository); without the variable `TERRAFORM_PROVIDER_REPO` the `terraform-registry` job does not run and the zips are only in the Release.

1. **The mirror repository:** public, `rafaelpontani/terraform-provider-taba`. It can be created empty: the first `mirror.sh` pushes the `main` branch, and after that it replaces its tree on each version.
2. **The signing key:** an **RSA** key (4096 bits; the Terraform Registry refuses ECC), with a passphrase, used only for this: `gpg --full-generate-key` (kind "RSA and RSA"), then `gpg --armor --export-secret-keys <id>` for the secret one and `gpg --armor --export <id>` for the public one.
3. **The mirror token:** a fine-grained personal access token (Settings → Developer settings → Fine-grained tokens) with the owner `rafaelpontani`, **Only select repositories** = `terraform-provider-taba`, the permission **Contents: Read and write** (Metadata read-only comes with it) and an expiry date; nothing on `rafaelpontani/taba`. In the current form the permission is added with **Add permissions** → Contents, then **Read and write**; a token with only the repository selected can clone but its push gets `403`. The `GITHUB_TOKEN` of a workflow cannot write to another repository.
4. **In the `release` environment** of `rafaelpontani/taba`: the secrets `TERRAFORM_GPG_PRIVATE_KEY` (the secret key in ASCII armor), `TERRAFORM_GPG_PASSPHRASE` and `TERRAFORM_MIRROR_TOKEN`; then the repository variable `TERRAFORM_PROVIDER_REPO=rafaelpontani/terraform-provider-taba` (last: it turns the job on). The `gh secret set` prompts look the same, so a swap is easy and only shows in the job: the token in the passphrase gives `gpg: signing failed: Bad passphrase`, the passphrase in the token gives `URL rejected: No host part in the URL` at `mirror.sh`. To set the passphrase only when it signs, as the job does:

   ```bash
   read -rsp "passphrase: " P; echo
   echo test | gpg --batch --pinentry-mode loopback --passphrase "$P" -u <id> --clearsign >/dev/null \
     && printf "%s" "$P" | gh secret set TERRAFORM_GPG_PASSPHRASE --env release -R rafaelpontani/taba
   unset P
   ```
5. **After the first Release in the mirror:**
   - **Terraform Registry:** the publication moved into **HCP Terraform** (registry.terraform.io/sign-in only leads there). On app.terraform.io, in an organization (`taba`), **Registry → Public namespaces**: claim the namespace `rafaelpontani` (it installs the HCP Terraform GitHub App on the account; a popup blocker makes it fail), add the public key in the namespace **Settings → GPG keys**, then **Publish provider** with the mirror repository (category Communication & Messaging). A namespace belongs to one organization.
   - **OpenTofu Registry:** the issue forms of `opentofu/registry`, **Submit new Provider** (`rafaelpontani/terraform-provider-taba`) and **Submit new Provider Signing Key** (namespace `rafaelpontani`, the public key); only through the form in the browser, not `gh`. A bot validates each one and opens a pull request that the OpenTofu team merges.

   The registries read the next Releases by themselves.

The token expires: renew it before the date, or the job fails at `mirror.sh` after everything else is published (the job can run again for the same version: `mirror.sh` is idempotent).

### Pulumi provider

The provider is packaged with every version and published through the mirror and the three package registries (D212, D213, [41-pulumi.md](41-pulumi.md#publication)). **All of it is set up and runs with every version**: the mirror since v0.3.9, nuget.org since 0.3.11, npm since 0.3.17 and PyPI since 0.3.18. The steps below are what the maintainer created once, kept to redo them (a new repository, an expired token). Each destination is independent, and its variable is the last step of it (it turns the job on); without it, the job does not run and the files are only in the Release.

1. **The mirror repository:** public, `rafaelpontani/pulumi-taba`, created empty. The first `mirror.sh` pushes `main`; after that it replaces its tree on each version, and creates the tags `vX.Y.Z` and `sdk/vX.Y.Z` and the Release.
2. **The mirror token:** a fine-grained personal access token with the owner `rafaelpontani`, **Only select repositories** = `pulumi-taba`, the permission **Contents: Read and write** and an expiry date; nothing on `rafaelpontani/taba` (the `GITHUB_TOKEN` of a workflow cannot write to another repository). A token that can only read clones but gets `403` at the push; a wrong value gets `401` at the clone. Set it without the value passing through the history or the screen:

   ```bash
   read -rsp "token: " T; echo
   printf "%s" "$T" | gh secret set PULUMI_MIRROR_TOKEN --env release -R rafaelpontani/taba
   unset T
   gh variable set PULUMI_PROVIDER_REPO --body rafaelpontani/pulumi-taba -R rafaelpontani/taba   # last
   ```
3. **npm** (`pulumi-taba`, unscoped like `taba-client`, D229): a trusted publisher can only be set on a package that already exists, so the first version is published by hand from the `.tgz` of the Release, with the maintainer logged in (`npm login --auth-type=web`, then `npm publish <file> --access public`, which asks for the 2FA); no access token is created. Then, in the package **Settings → Trusted Publisher**, choose GitHub Actions: repository `rafaelpontani/taba`, workflow `release.yml`, environment `release`, and tick **Allow npm publish** (since September 2026 a new trusted publisher only allows `npm stage publish`). The configuration expires if the workflow does not publish within 2 days, so set it up right before a candidate. Then `gh variable set PULUMI_NPM --body true -R rafaelpontani/taba`. The `repository` of the generated `package.json` must be `rafaelpontani/taba` (npm checks it against the workflow): `scripts/generate.sh` writes it. The Node.js connector `taba-client` was set up the same way, with the variable `CONNECTOR_NPM`.
4. **PyPI** (`pulumi-taba`): in the account, **Publishing → Add a new pending publisher** (it works before the project exists): project `pulumi-taba`, owner `rafaelpontani`, repository `taba`, workflow `release.yml`, environment `release`. PyPI refuses a second pending publisher with the same repository, workflow and environment, and a token picks the most specific pending publisher, so set up one new project at a time: wait until the first one exists before registering the pending publisher of the next (D230). Then `gh variable set PULUMI_PYPI --body true -R rafaelpontani/taba`.
5. **nuget.org** (`Taba.Pulumi`): the Trusted Publishing policy of the account that already publishes `Taba.Client` (repository `rafaelpontani/taba`, workflow `release.yml`, environment `release`) is the same one, so `PULUMI_NUGET_USER` has the value of `NUGET_USER`. A package id is reserved by its first push: if the policy does not cover a new id, push the first version by hand with an API key whose scope includes `Taba.Pulumi`. Then `gh variable set PULUMI_NUGET_USER --body <account> -R rafaelpontani/taba`.

The first version published is the test of the whole chain: use a candidate (`-rc.N`), which goes to the `next` tag of npm and to a pre-release of PyPI and GitHub, and check it as a user would (`pulumi plugin install ... --server github://api.github.com/rafaelpontani/pulumi-taba` and a program that installs the package of the language). The listing in the Pulumi Registry is a separate step, after the first final version ([roadmap](32-roadmap.md)). A published version cannot be deleted from npm, PyPI or nuget.org, so a mistake becomes a new version.

The mirror token expires: renew it before the date, or the job fails at `mirror.sh` after the packages are published (the job can run again for the same version: it is idempotent).

## What is not yet automated

- 🟡 **Integration job**: the connectors' contract tests (`contract-connectors.yml`) and the gateways' (`contract-gateway.yml`, `contract-gateway-broker.yml`) **do run in CI**, on pull requests to `release`. `docker/validate.sh` runs in `release.yml` (job `validate`), before the tag of every version. `connectors/csharp/scripts/integration.sh` **does not run in CI**: it exists and works by hand.
- ⬜ The chart's e2e cases (`deploy/helm/tests/run.sh 01 05 …`, with kind) run by hand.
- ⬜ Publishing of the PHP connector at Packagist (Rust, C#, Node.js, Python, Ruby, Java and Go are automated; PRB-079). Meanwhile its file goes to the Release (job `connector-packages`).
- ⬜ Automatic verification of the **documentation** in CI: see `doc/pt-BR/scripts/verificar.mjs` below.

## Automatic verification of this documentation

`node doc/pt-BR/scripts/verificar.mjs` (from the root) checks, without network and without compiling:

| Check | Fails when |
|---|---|
| Markdown links between files of `doc/pt-BR` and to the repository | The file or the anchor does not exist |
| Metadata | `resumo`, `status`, `verificado-em` or `fontes` is missing at the top, or the "Fontes e provas" section is missing |
| Metadata in valid YAML (every language folder) | A value without quotes has `: ` or ` #`, or starts with a YAML indicator (`` ` `` `[` `{` `"` …): the GitHub page and the VS Code preview fail to read the block. `node doc/pt-BR/scripts/metadados.mjs --corrigir` puts those values in double quotes |
| Configuration parameters | A key of `config/params/mod.rs` does not appear in [22-configuration.md](22-configuration.md), or the document cites a nonexistent key |
| Error codes | An `ErrorCode` of the code does not appear in [19-errors-and-limits.md](19-errors-and-limits.md) (or vice versa) |
| Routes | A route registered in the code (`.route(…)` and the cluster map) is not cited in the API documents |
| Use cases | A `UC-…` cited in the documents does not exist in the cards of 26a/26b |
| Metrics | A metric of `telemetry/metrics/defs.rs` does not appear in [13-observability.md](13-observability.md) |
| Diagrams | Every `../diagrams/img/…` image exists, and every remaining `🖼️ DIAGRAMA PLANEJADO` block carries `tipo:` and `objetivo:` |

The script currently checks the `doc/pt-BR` folder (the Portuguese keys `resumo`, `fontes`…). A second script, `node doc/pt-BR/scripts/verificar-idiomas.mjs`, checks that the language folders say the same thing: every document exists in every folder (by its number prefix), the metadata has the keys of each language (`summary`, `sources`, `verified-on` in `en-US`), links and anchors resolve inside each folder, and the `UC-…`, `D…` and `PRB-…` codes, code blocks, images and tables are the same on both sides. Both can enter CI as a cheap PR job (Node only).

## Sources and evidence

- `.github/workflows/{ci,build-server,build-connector-rust,build-connector-csharp,contract-connectors,contract-gateway,contract-gateway-broker,release,scorecard,codeql,vulnerabilities,fuzzing,docs-site,registry-descriptions}.yml`, `.github/codeql/codeql-config.yml`, `.clusterfuzzlite/`, `crates/taba-node/fuzz/`, `.github/actions/node-binary/action.yml`, `.github/actions/rust/action.yml`, `.github/rust-toolchain.toml`, `.github/scripts/set-version.sh`, `.github/scripts/package-connectors.sh`, `docker/hub/`, `.github/dependabot.yml`, `.releaserc.json`, `.github/actions/{registry-login,provenance}/action.yml`, `Dockerfile`, `Dockerfile.ci`, `docker-compose.dev.yml`, `docker/validate.sh`, `docker/cluster.sh`, `connectors/csharp/Directory.Build.props`, `connectors/rust/{Cargo.toml,client/Cargo.toml,cli/Cargo.toml}`, `SECURITY.md`.
- Decisions: D159 to D163, D226 to D228, D269, D348, D365 ([30-decisions.md](30-decisions.md)).
- Use cases: there are no pipeline `UC-` cases; validation is `docker/validate.sh` ([25-testing.md](25-testing.md)), run by the `validate` job.
