//! `taba-cli upgrade` end to end, minus the network and the new binary: a fake GitHub, and a real folder where the
//! program is replaced.

use std::collections::HashMap;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use taba_cli::app::{run, Package, Platform};
use taba_cli::profile::Os;
use taba_cli::tui::Terminal;
use taba_client::http::Response;
use taba_client::{Client, Config, Error as ApiError};

const RELEASES: &str = "https://github.com/rafaelpontani/taba/releases";
const CDN: &str = "https://cdn.example/file?sig=a%2Fb";
const NEW: &[u8] = b"the new binary";
/// The SHA256 of `NEW`.
const NEW_SHA: &str = "64569ce4b96d24bada72047740c74f584e2c7350f231713695f162b8821db5fd";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Fake {
    dir: PathBuf,
    os: Os,
    env: HashMap<String, String>,
    pages: HashMap<String, Response>,
    asked: Mutex<Vec<String>>,
    /// What the new binary answers to `--version`.
    says: Result<String, String>,
    package: Option<Package>,
    /// The packages handed to the system: the name of the file and what was in it.
    installed: Mutex<Vec<(String, Vec<u8>)>>,
    refuses: bool,
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Platform for Fake {
    fn env(&self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }
    fn os(&self) -> Os {
        self.os
    }
    fn stdin_is_tty(&self) -> bool {
        false
    }
    fn stdout_is_tty(&self) -> bool {
        false
    }
    fn client(&self, _: Config) -> Result<Client, ApiError> {
        panic!("upgrade does not call the server")
    }
    fn exec(&self, _: &str, _: &[u8]) -> io::Result<i32> {
        panic!("upgrade does not use the shell")
    }
    fn terminal(&self) -> Option<Box<dyn Terminal>> {
        None
    }
    fn fetch(&self, url: &str) -> Result<Response, String> {
        self.asked.lock().unwrap().push(url.to_owned());
        if self.pages.is_empty() {
            return Err("no network".to_owned());
        }
        Ok(self.pages.get(url).cloned().unwrap_or(page(404, &[], b"")))
    }
    fn current_exe(&self) -> io::Result<PathBuf> {
        Ok(self.exe())
    }
    fn version_of(&self, binary: &Path) -> io::Result<String> {
        assert_eq!(std::fs::read(binary)?, NEW);
        self.says.clone().map_err(io::Error::other)
    }
    fn package_of(&self, _: &Path) -> Option<Package> {
        self.package
    }
    fn install_package(&self, kind: Package, file: &Path) -> io::Result<()> {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        self.installed
            .lock()
            .unwrap()
            .push((name, std::fs::read(file)?));
        if self.refuses {
            return Err(io::Error::other("`sudo dpkg -i` ended with 1"));
        }
        if kind == Package::Msi {
            assert!(!self.exe().exists(), "the running program stepped aside");
            std::fs::write(self.exe(), NEW)?;
        }
        Ok(())
    }
}

fn page(status: u16, headers: &[(&str, &str)], body: &[u8]) -> Response {
    Response {
        status,
        headers: headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        body: body.to_vec(),
    }
}

fn file_name(os: Os) -> String {
    let arch = std::env::consts::ARCH;
    match os {
        Os::Windows => format!("taba-cli-9.9.9-{arch}-pc-windows-msvc.exe"),
        Os::MacOs => format!("taba-cli-9.9.9-{arch}-apple-darwin"),
        Os::Linux => format!("taba-cli-9.9.9-{arch}-unknown-linux-musl"),
    }
}

impl Fake {
    /// The program installed in `<dir>/bin` and a GitHub whose latest release is 9.9.9.
    fn new(os: Os) -> Fake {
        let dir = std::env::temp_dir().join(format!(
            "taba-cli-upgrade-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        let name = file_name(os);
        let tag = format!("{RELEASES}/tag/v9.9.9");
        let mut fake = Fake {
            dir,
            os,
            env: HashMap::new(),
            pages: HashMap::new(),
            asked: Mutex::new(Vec::new()),
            says: Ok("taba-cli 9.9.9 (API contract 1) commit abc\n".to_owned()),
            package: None,
            installed: Mutex::new(Vec::new()),
            refuses: false,
        };
        fake.page(
            &format!("{RELEASES}/latest"),
            page(302, &[("Location", &tag)], b""),
        );
        fake.sums(&format!("00  other\n{NEW_SHA}  {name}\n"));
        fake.page(
            &format!("{RELEASES}/download/v9.9.9/{name}"),
            page(302, &[("location", CDN)], b""),
        );
        fake.page(CDN, page(200, &[], NEW));
        std::fs::write(fake.exe(), b"the old binary").unwrap();
        fake
    }

    fn page(&mut self, url: &str, response: Response) {
        self.pages.insert(url.to_owned(), response);
    }

    fn sums(&mut self, text: &str) {
        self.page(
            &format!("{RELEASES}/download/v9.9.9/SHA256SUMS"),
            page(200, &[], text.as_bytes()),
        );
    }

    fn exe(&self) -> PathBuf {
        self.dir.join("bin").join(match self.os {
            Os::Windows => "taba-cli.exe",
            _ => "taba-cli",
        })
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(
            self,
            &args,
            &mut out,
            &mut err,
            &mut Cursor::new(Vec::new()),
        );
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir.join("bin"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The old binary is where it was and nothing else is in the folder.
    fn assert_untouched(&self) {
        assert_eq!(std::fs::read(self.exe()).unwrap(), b"the old binary");
        assert_eq!(self.files().len(), 1, "{:?}", self.files());
    }
}

/// UC: UC-CLI-075
#[test]
fn it_replaces_the_program_with_the_latest_release_of_each_system() {
    for os in [Os::Linux, Os::MacOs, Os::Windows] {
        let fake = Fake::new(os);
        let (code, out, err) = fake.run(&["upgrade"]);
        assert_eq!(code, 0, "{os:?}: {err}");
        assert!(out.contains("-> 9.9.9"), "{out}");
        assert_eq!(std::fs::read(fake.exe()).unwrap(), NEW);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(fake.exe()).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "it can be run");
        }
        // Windows keeps the old one aside (it may be running); the next upgrade deletes it.
        let aside = if os == Os::Windows { 2 } else { 1 };
        assert_eq!(fake.files().len(), aside, "{:?}", fake.files());
        let (code, _, err) = fake.run(&["upgrade"]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(fake.files().len(), aside, "{:?}", fake.files());
    }
}

/// UC: UC-CLI-075
#[test]
fn check_only_says_that_there_is_a_newer_one() {
    let fake = Fake::new(Os::Linux);
    let (code, out, _) = fake.run(&["upgrade", "--check"]);
    assert_eq!(code, 0);
    assert!(out.contains("9.9.9 is available"), "{out}");
    assert_eq!(fake.asked.lock().unwrap().len(), 1, "nothing is downloaded");
    fake.assert_untouched();
}

/// UC: UC-CLI-075
#[test]
fn nothing_is_downloaded_when_it_is_up_to_date_or_newer() {
    for tag in [env!("CARGO_PKG_VERSION"), "0.0.1"] {
        let mut fake = Fake::new(Os::Linux);
        let to = format!("{RELEASES}/tag/v{tag}");
        fake.page(
            &format!("{RELEASES}/latest"),
            page(302, &[("Location", &to)], b""),
        );
        let (code, out, _) = fake.run(&["upgrade"]);
        assert_eq!(code, 0);
        assert!(out.contains("is up to date"), "{out}");
        fake.assert_untouched();
    }
}

/// UC: UC-CLI-075
#[test]
fn a_version_can_be_chosen_and_must_exist() {
    let fake = Fake::new(Os::Linux);
    assert_eq!(fake.run(&["upgrade", "v9.9.9"]).0, 0);
    assert_eq!(std::fs::read(fake.exe()).unwrap(), NEW);

    let fake = Fake::new(Os::Linux);
    let (code, _, err) = fake.run(&["upgrade", "8.8.8"]);
    assert_eq!(code, 1);
    assert!(err.contains("there is no release 8.8.8"), "{err}");
    let (code, _, err) = fake.run(&["upgrade", "../../x"]);
    assert_eq!(code, 2);
    assert!(err.contains("is not a version"), "{err}");
    fake.assert_untouched();
}

/// UC: UC-CLI-076
#[test]
fn a_binary_that_is_not_the_published_one_or_does_not_run_changes_nothing() {
    let mut fake = Fake::new(Os::Linux);
    fake.sums(&format!("{}  {}\n", "0".repeat(64), file_name(Os::Linux)));
    let (code, _, err) = fake.run(&["upgrade"]);
    assert_eq!(code, 5);
    assert!(err.contains("SHA256"), "{err}");
    fake.assert_untouched();

    let mut fake = Fake::new(Os::Windows);
    fake.says = Err("bad image".to_owned());
    let (code, _, err) = fake.run(&["upgrade"]);
    assert_eq!(code, 5);
    assert!(err.contains("does not run on this system"), "{err}");
    fake.assert_untouched();

    let mut fake = Fake::new(Os::Linux);
    fake.says = Ok("taba-cli 1.0.0 (API contract 1)".to_owned());
    assert_eq!(fake.run(&["upgrade"]).0, 5);
    fake.assert_untouched();
}

/// UC: UC-CLI-076
#[test]
fn a_release_without_this_system_no_network_and_a_plain_http_redirect_are_errors() {
    let mut fake = Fake::new(Os::MacOs);
    fake.sums("00  other\n");
    let (code, _, err) = fake.run(&["upgrade"]);
    assert_eq!(code, 1);
    assert!(err.contains("has no binary for"), "{err}");
    fake.assert_untouched();

    let mut fake = Fake::new(Os::Linux);
    fake.page(
        &format!("{RELEASES}/download/v9.9.9/SHA256SUMS"),
        page(302, &[("Location", "http://cdn.example/x")], b""),
    );
    let (code, _, err) = fake.run(&["upgrade"]);
    assert_eq!(code, 1);
    assert!(err.contains("not https"), "{err}");
    fake.assert_untouched();

    let mut fake = Fake::new(Os::Linux);
    fake.pages.clear();
    assert_eq!(fake.run(&["upgrade"]).0, 3);
    fake.assert_untouched();
}

/// UC: UC-CLI-077
#[test]
fn a_program_that_cargo_or_docker_takes_care_of_is_left_to_them() {
    let fake = Fake::new(Os::Linux);
    std::fs::write(fake.dir.join(".crates.toml"), "").unwrap();
    let (code, _, err) = fake.run(&["upgrade"]);
    assert_eq!(code, 2);
    assert!(err.contains("cargo install taba-cli --locked"), "{err}");
    assert_eq!(
        fake.run(&["upgrade", "--check"]).0,
        0,
        "--check still answers"
    );
    fake.assert_untouched();

    let mut fake = Fake::new(Os::Linux);
    fake.env.insert("TABA_CLI_INSTALL".into(), "docker".into());
    let (code, _, err) = fake.run(&["upgrade"]);
    assert_eq!(code, 2);
    assert!(err.contains("docker pull"), "{err}");
    fake.assert_untouched();
}

/// UC: UC-CLI-077
#[test]
fn a_program_from_a_system_package_is_updated_by_the_package_of_the_release() {
    let arch = std::env::consts::ARCH;
    let deb_arch = if arch == "aarch64" { "arm64" } else { "amd64" };
    for (kind, name) in [
        (Package::Deb, format!("taba-cli_9.9.9_{deb_arch}.deb")),
        (Package::Rpm, format!("taba-cli-9.9.9-1.{arch}.rpm")),
    ] {
        let mut fake = Fake::new(Os::Linux);
        fake.package = Some(kind);
        // A release without packages: the binary does not take the place of a file of the package.
        let (code, _, err) = fake.run(&["upgrade"]);
        assert_eq!(code, 1, "{err}");
        assert!(err.contains(&name), "{err}");

        fake.sums(&format!("{NEW_SHA}  {name}\n"));
        fake.page(
            &format!("{RELEASES}/download/v9.9.9/{name}"),
            page(200, &[], NEW),
        );
        let (code, out, err) = fake.run(&["upgrade"]);
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("-> 9.9.9"), "{out}");
        assert_eq!(
            *fake.installed.lock().unwrap(),
            [(name.clone(), NEW.to_vec())]
        );

        fake.refuses = true;
        let (code, _, err) = fake.run(&["upgrade"]);
        assert_eq!(code, 5);
        assert!(err.contains("could not install"), "{err}");

        fake.sums(&format!("{}  {name}\n", "0".repeat(64)));
        assert_eq!(fake.run(&["upgrade"]).0, 5);
        assert_eq!(
            fake.installed.lock().unwrap().len(),
            2,
            "a wrong SHA256 is never installed"
        );
        fake.assert_untouched();
    }
}

/// UC: UC-CLI-077
#[test]
fn a_program_from_the_windows_installer_is_updated_by_the_msi_and_comes_back_if_it_fails() {
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "x64",
    };
    let name = format!("taba-cli-9.9.9-{arch}.msi");
    let mut fake = Fake::new(Os::Windows);
    fake.package = Some(Package::Msi);
    fake.sums(&format!("{NEW_SHA}  {name}\n"));
    fake.page(
        &format!("{RELEASES}/download/v9.9.9/{name}"),
        page(200, &[], NEW),
    );
    fake.refuses = true;
    let (code, _, err) = fake.run(&["upgrade"]);
    assert_eq!(code, 5, "{err}");
    fake.assert_untouched();

    fake.refuses = false;
    let (code, _, err) = fake.run(&["upgrade"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(std::fs::read(fake.exe()).unwrap(), NEW);
}
