//! The real platform: environment, terminal, network and processes of the system.

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use taba_client::http::{Request, Response, Url};
use taba_client::transport::{TcpTransport, Timeouts, Transport, TransportError};
use taba_client::{Client, Config, Error as ApiError};

use crate::app::{Package, Platform};
use crate::profile::Os;
use crate::tui::{term::RawTerminal, Terminal};

pub struct RealPlatform;

impl Platform for RealPlatform {
    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn os(&self) -> Os {
        Os::current()
    }

    fn stdin_is_tty(&self) -> bool {
        io::stdin().is_terminal()
    }

    fn stdout_is_tty(&self) -> bool {
        io::stdout().is_terminal()
    }

    fn client(&self, config: Config) -> Result<Client, ApiError> {
        Client::new(config)
    }

    fn exec(&self, command: &str, stdin: &[u8]) -> io::Result<i32> {
        let mut child = shell(command).stdin(Stdio::piped()).spawn()?;
        if let Some(mut pipe) = child.stdin.take() {
            // The command may exit without reading everything; a broken pipe here is not an error.
            let _ = pipe.write_all(stdin);
        }
        Ok(child.wait()?.code().unwrap_or(-1))
    }

    fn terminal(&self) -> Option<Box<dyn Terminal>> {
        RawTerminal::open()
            .ok()
            .map(|t| Box::new(t) as Box<dyn Terminal>)
    }

    fn fetch(&self, url: &str) -> Result<Response, String> {
        let url = Url::parse(url)?;
        let request = Request {
            method: "GET".to_owned(),
            // Here the "base path" is everything after the host, the query included.
            target: match url.base_path.as_str() {
                "" => "/".to_owned(),
                path => path.to_owned(),
            },
            headers: vec![(
                "User-Agent".to_owned(),
                format!("taba-cli/{}", env!("CARGO_PKG_VERSION")),
            )],
            body: Vec::new(),
        };
        let timeouts = Timeouts {
            connect: Duration::from_secs(10),
            total: Duration::from_secs(300),
        };
        TcpTransport::new(None)
            .send(&url, &request, &timeouts)
            .map_err(|e| match e {
                TransportError::Timeout { .. } => format!("{} took too long to answer", url.host),
                TransportError::Connect(why)
                | TransportError::Io(why)
                | TransportError::Protocol(why) => format!("{}: {why}", url.host),
            })
    }

    fn current_exe(&self) -> io::Result<PathBuf> {
        let exe = std::env::current_exe()?;
        // A link stays and the file it points to is replaced. On Windows this would only add a verbatim prefix.
        if cfg!(windows) {
            Ok(exe)
        } else {
            exe.canonicalize()
        }
    }

    fn version_of(&self, path: &Path) -> io::Result<String> {
        let out = Command::new(path)
            .arg("--version")
            .stdin(Stdio::null())
            .output()?;
        if !out.status.success() {
            return Err(io::Error::other(format!("it ended with {}", out.status)));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn package_of(&self, exe: &Path) -> Option<Package> {
        if cfg!(windows) {
            // The folder and the key that packaging/taba-cli.wxs creates.
            let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs\\Taba");
            let ours = exe
                .parent()
                .is_some_and(|dir| dir.as_os_str().eq_ignore_ascii_case(folder.as_os_str()));
            let key = ["query", "HKCU\\Software\\Taba\\taba-cli", "/v", "Installer"];
            return (ours && succeeds(Command::new("reg").args(key))).then_some(Package::Msi);
        }
        if exe.parent() != Some(Path::new("/usr/bin")) {
            return None;
        }
        // Both only answer with success when a package owns the file.
        if succeeds(Command::new("dpkg").arg("-S").arg(exe)) {
            Some(Package::Deb)
        } else if succeeds(Command::new("rpm").arg("-qf").arg(exe)) {
            Some(Package::Rpm)
        } else {
            None
        }
    }

    fn install_package(&self, kind: Package, file: &Path) -> io::Result<()> {
        if kind == Package::Msi {
            // Without the Restart Manager, which would close this very program.
            let status = Command::new("msiexec")
                .arg("/i")
                .arg(file)
                .args(["/qn", "/norestart", "MSIRESTARTMANAGERCONTROL=Disable"])
                .status()?;
            // 3010: installed, and something only goes away at the next restart (the program put aside).
            return match status.code() {
                Some(0 | 3010) => Ok(()),
                _ => Err(io::Error::other(format!("msiexec ended with {status}"))),
            };
        }
        // An older version can be chosen on purpose, hence `--oldpackage` (`dpkg -i` needs no option for it).
        let command: &[&str] = match kind {
            Package::Deb => &["dpkg", "-i"],
            _ => &["rpm", "-U", "--oldpackage", "--replacepkgs"],
        };
        let id = Command::new("id").arg("-u").output()?;
        let root = id.stdout.trim_ascii() == b"0";
        let words: Vec<&str> = (!root)
            .then_some("sudo")
            .into_iter()
            .chain(command.iter().copied())
            .collect();
        let status = Command::new(words[0])
            .args(&words[1..])
            .arg(file)
            .status()
            .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", words[0])))?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "`{}` ended with {status}",
                words.join(" ")
            )))
        }
    }
}

fn succeeds(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn shell(command: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new("cmd");
    // "args" would escape the inner quotes in a way "cmd" does not read. With "/S" it drops only the outer pair.
    c.raw_arg(format!("/S /C \"{command}\""));
    c
}

#[cfg(not(windows))]
fn shell(command: &str) -> Command {
    let mut c = Command::new("sh");
    c.args(["-c", command]);
    c
}
