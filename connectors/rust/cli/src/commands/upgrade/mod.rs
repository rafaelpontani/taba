//! `taba-cli upgrade`: replaces this binary with the one of the latest final GitHub Release (or of the version
//! given), for the system and the architecture it runs on (doc 20, "Upgrade"). It checks the SHA256 against the
//! Release's `SHA256SUMS` and runs the new binary once before it takes the place of the old one. A program that came
//! from a `.deb`, `.rpm` or `.msi` is updated by the package of the same Release.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use taba_client::http::Response;
use taba_client::Error as ApiError;

use crate::app::{CliError, Command, Ctx, Package};
use crate::args::{flag, Parsed};
use crate::profile::Os;

const RELEASES: &str = "https://github.com/rafaelpontani/taba/releases";
const MAX_REDIRECTS: usize = 5;

pub fn commands() -> Vec<Command> {
    vec![Command {
        path: &["upgrade"],
        args: "[version]",
        summary: "Replaces this program with the latest final release on GitHub, or with the version given. --check only says if there is a newer one.",
        min_pos: 0,
        max_pos: 1,
        opts: vec![flag("check")],
        run: upgrade,
    }]
}

fn upgrade(ctx: &mut Ctx<'_>, p: &Parsed) -> Result<(), CliError> {
    let current = env!("CARGO_PKG_VERSION");
    let asked = p.positional.first().map(|v| v.trim_start_matches('v'));
    if let Some(v) = asked.filter(|v| version_key(v).is_none()) {
        return Err(CliError::usage(format!(
            "`{v}` is not a version (use X.Y.Z or X.Y.Z-rc.N)"
        )));
    }
    let wanted = match asked {
        Some(v) => v.to_owned(),
        None => latest(ctx)?,
    };
    // Without a version it never goes back: a candidate newer than the latest final stays.
    let up_to_date = match asked {
        Some(v) => v == current,
        None => version_key(&wanted) <= version_key(current),
    };
    if up_to_date {
        return say(
            ctx,
            &format!("taba-cli {current} is up to date (release {wanted})."),
        );
    }
    if p.flag("check") {
        return say(
            ctx,
            &format!("taba-cli {wanted} is available (this is {current}). Run: taba-cli upgrade"),
        );
    }

    let os = ctx.platform.os();
    let exe = ctx
        .platform
        .current_exe()
        .map_err(|e| CliError::File(format!("could not find where this program is: {e}")))?;
    if let Some(how) = managed(&exe, ctx.env("TABA_CLI_INSTALL").as_deref()) {
        return Err(CliError::usage(how));
    }

    let target = target(os, std::env::consts::ARCH).ok_or_else(|| {
        unavailable(format!(
            "no release has a binary for this system ({})",
            std::env::consts::ARCH
        ))
    })?;
    let package = ctx.platform.package_of(&exe);
    let name = match package {
        Some(kind) => package_asset(&wanted, kind, std::env::consts::ARCH),
        None => asset(&wanted, &target),
    };
    let base = format!("{RELEASES}/download/v{wanted}");
    let sums = download(ctx, &format!("{base}/SHA256SUMS"))?
        .ok_or_else(|| unavailable(format!("there is no release {wanted}")))?;
    let expected = checksum(&String::from_utf8_lossy(&sums), &name).ok_or_else(|| {
        unavailable(format!(
            "the release {wanted} has no binary for {target} ({name})"
        ))
    })?;
    if !ctx.globals.quiet {
        let _ = writeln!(ctx.err, "Downloading taba-cli {wanted} ({target})...");
    }
    let binary = download(ctx, &format!("{base}/{name}"))?
        .ok_or_else(|| unavailable(format!("the release {wanted} has no file {name}")))?;
    let actual = sha256(&binary);
    if actual != expected {
        return Err(CliError::File(format!(
            "the SHA256 of {name} does not match (expected {expected}, got {actual}); nothing was changed"
        )));
    }

    match package {
        Some(kind) => install_package(ctx, &exe, kind, &name, &binary)?,
        None => install(ctx, &exe, &binary, &wanted)?,
    }
    say(
        ctx,
        &format!("taba-cli {current} -> {wanted}: {}", exe.display()),
    )
}

fn say(ctx: &mut Ctx<'_>, text: &str) -> Result<(), CliError> {
    if ctx.globals.quiet {
        return Ok(());
    }
    ctx.say(text)
}

fn unavailable(message: String) -> CliError {
    CliError::Api(ApiError::from_message("upgrade.unavailable", message))
}

fn network(message: String) -> CliError {
    CliError::Api(ApiError::from_message("client.network", message))
}

/// `X.Y.Z` or `X.Y.Z-rc.N` in the order of the releases (a candidate comes before its final).
fn version_key(text: &str) -> Option<(u64, u64, u64, u64)> {
    // Only digits: `parse` alone would take a sign, and the text becomes part of an address.
    let number = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<u64>().ok())
            .flatten()
    };
    let (version, candidate) = match text.split_once("-rc.") {
        Some((v, n)) => (v, number(n)?),
        None => (text, u64::MAX),
    };
    let mut parts = version.split('.').map(number);
    let key = (parts.next()??, parts.next()??, parts.next()??, candidate);
    parts.next().is_none().then_some(key)
}

/// The Rust target of the release binary for this system.
fn target(os: Os, arch: &str) -> Option<String> {
    if !matches!(arch, "x86_64" | "aarch64") {
        return None;
    }
    let system = match os {
        Os::Windows => "pc-windows-msvc",
        Os::MacOs => "apple-darwin",
        Os::Linux => "unknown-linux-musl",
    };
    Some(format!("{arch}-{system}"))
}

/// The name of the binary on the Release, the same that release.yml gives it.
fn asset(version: &str, target: &str) -> String {
    let extension = if target.contains("windows") {
        ".exe"
    } else {
        ""
    };
    format!("taba-cli-{version}-{target}{extension}")
}

/// The name of the package on the Release, the same that `scripts/package.sh` and `package.ps1` give it.
fn package_asset(version: &str, kind: Package, arch: &str) -> String {
    match kind {
        Package::Rpm => format!("taba-cli-{version}-1.{arch}.rpm"),
        Package::Msi => {
            let arch = if arch == "aarch64" { "arm64" } else { "x64" };
            format!("taba-cli-{version}-{arch}.msi")
        }
        Package::Deb => {
            let arch = if arch == "aarch64" { "arm64" } else { "amd64" };
            format!("taba-cli_{version}_{arch}.deb")
        }
    }
}

/// When something else takes care of this binary, how to update it there.
fn managed(exe: &Path, install: Option<&str>) -> Option<String> {
    if install == Some("docker") {
        return Some(
            "this is the Docker image; update it with: docker pull rafaelpontani/taba-cli"
                .to_owned(),
        );
    }
    let dir = exe.parent()?;
    // `cargo install` keeps the record of what it installed next to its `bin`.
    if dir.parent()?.join(".crates.toml").is_file() {
        return Some(
            "taba-cli was installed by cargo; update it with: cargo install taba-cli --locked"
                .to_owned(),
        );
    }
    None
}

/// The version of the latest final Release: `/releases/latest` redirects to `/releases/tag/vX.Y.Z` (candidates are
/// pre-releases, and GitHub skips them).
fn latest(ctx: &Ctx<'_>) -> Result<String, CliError> {
    let mut url = format!("{RELEASES}/latest");
    for _ in 0..MAX_REDIRECTS {
        let response = fetch(ctx, &url)?;
        let Some(next) = redirect(&response)? else {
            break;
        };
        if let Some((_, version)) = next.split_once("/releases/tag/v") {
            if version_key(version).is_some() {
                return Ok(version.to_owned());
            }
        }
        url = next;
    }
    Err(unavailable(
        "could not find out the latest release on GitHub".to_owned(),
    ))
}

/// Follows the redirects of a Release file; `None` if it does not exist.
fn download(ctx: &Ctx<'_>, url: &str) -> Result<Option<Vec<u8>>, CliError> {
    let mut url = url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        let response = fetch(ctx, &url)?;
        if let Some(next) = redirect(&response)? {
            url = next;
            continue;
        }
        return match response.status {
            200 => Ok(Some(response.body)),
            404 => Ok(None),
            status => Err(unavailable(format!("GitHub answered {status} to {url}"))),
        };
    }
    Err(unavailable("too many redirects from GitHub".to_owned()))
}

fn fetch(ctx: &Ctx<'_>, url: &str) -> Result<Response, CliError> {
    ctx.platform.fetch(url).map_err(network)
}

/// Where the response sends to, only over HTTPS: the checksum file comes the same way as the binary.
fn redirect(response: &Response) -> Result<Option<String>, CliError> {
    if !(300..400).contains(&response.status) {
        return Ok(None);
    }
    match response.header("Location") {
        Some(to) if to.starts_with("https://") => Ok(Some(to.to_owned())),
        _ => Err(unavailable(
            "GitHub redirected to an address that is not https".to_owned(),
        )),
    }
}

/// The hash of `name` in a `SHA256SUMS` (`<hash>  <name>`, or `<hash> *<name>`).
fn checksum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.split_once(' ')?;
        (file.trim_start_matches([' ', '*']).trim_end() == name).then(|| hash.to_ascii_lowercase())
    })
}

fn sha256(bytes: &[u8]) -> String {
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes);
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Hands the package to the system. The folder is new and only ours: what root installs is what was checked.
fn install_package(
    ctx: &Ctx<'_>,
    exe: &Path,
    kind: Package,
    name: &str,
    content: &[u8],
) -> Result<(), CliError> {
    let mut random = [0u8; 8];
    aws_lc_rs::rand::fill(&mut random)
        .map_err(|_| CliError::File("could not get a random name".to_owned()))?;
    let random: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let dir = std::env::temp_dir().join(format!("taba-cli-upgrade-{random}"));
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    let file = dir.join(name);
    let done = builder
        .create(&dir)
        .and_then(|_| fs::write(&file, content))
        .and_then(|_| {
            // The installer cannot replace a program that runs, and this one does: it steps aside.
            let old = match kind {
                Package::Msi => Some(step_aside(exe)?),
                _ => None,
            };
            let done = ctx.platform.install_package(kind, &file);
            if let Some(old) = old.filter(|_| !exe.exists()) {
                let _ = fs::rename(old, exe);
            }
            done
        })
        .map_err(|e| CliError::File(format!("could not install {name}: {e}")));
    let _ = fs::remove_dir_all(&dir);
    done
}

/// Writes the new binary next to the old one, runs it once and puts it in place.
fn install(ctx: &Ctx<'_>, exe: &Path, binary: &[u8], version: &str) -> Result<(), CliError> {
    let windows = ctx.platform.os() == Os::Windows;
    let dir = exe.parent().unwrap_or(Path::new("."));
    let new = dir.join(format!(
        ".taba-cli-upgrade-{}{}",
        std::process::id(),
        if windows { ".exe" } else { "" }
    ));
    let done = write_binary(&new, binary)
        .map_err(|e| {
            let hint = match e.kind() {
                std::io::ErrorKind::PermissionDenied if windows => {
                    " (run it again in a terminal opened as administrator)"
                }
                std::io::ErrorKind::PermissionDenied => " (run it again with sudo)",
                _ => "",
            };
            CliError::File(format!("could not write in {}: {e}{hint}", dir.display()))
        })
        .and_then(|_| {
            let says = ctx.platform.version_of(&new).map_err(|e| {
                CliError::File(format!(
                    "the new binary does not run on this system: {e}; nothing was changed"
                ))
            })?;
            if says.split_whitespace().nth(1) != Some(version) {
                return Err(CliError::File(format!(
                    "the new binary did not answer as version {version} (`{}`); nothing was changed",
                    says.trim()
                )));
            }
            replace(exe, &new, windows).map_err(|e| {
                CliError::File(format!("could not replace {}: {e}", exe.display()))
            })
        });
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done
}

fn write_binary(path: &Path, binary: &[u8]) -> std::io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o755);
    }
    let mut out = options.open(path)?;
    out.write_all(binary)?;
    out.sync_all()
}

/// Windows does not let a running program be overwritten or deleted, but lets it be renamed: the old one steps
/// aside and the next upgrade deletes it. Elsewhere the rename replaces it.
fn replace(exe: &Path, new: &Path, running: bool) -> std::io::Result<()> {
    if !running {
        return fs::rename(new, exe);
    }
    let old = step_aside(exe)?;
    fs::rename(new, exe).inspect_err(|_| {
        let _ = fs::rename(&old, exe);
    })
}

fn step_aside(exe: &Path) -> std::io::Result<PathBuf> {
    remove_old(exe);
    let old = PathBuf::from(format!("{}.old-{}", exe.display(), std::process::id()));
    fs::rename(exe, &old)?;
    Ok(old)
}

/// Deletes what earlier upgrades left behind; one that still runs stays for the next time.
fn remove_old(exe: &Path) {
    let (Some(dir), Some(name)) = (exe.parent(), exe.file_name()) else {
        return;
    };
    let prefix = format!("{}.old-", name.to_string_lossy());
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests;
