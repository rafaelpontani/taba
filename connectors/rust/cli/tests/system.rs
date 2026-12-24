//! The real platform (`RealPlatform`), against the system the tests run on.

use taba_cli::app::Platform;
use taba_cli::system::RealPlatform;

/// UC: UC-CLI-074
#[test]
fn exec_gives_the_command_to_the_shell_with_its_quotes_as_they_were_typed() {
    let dir = std::env::temp_dir().join(format!("taba-cli exec {}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("out file.txt");
    let command = format!("echo done> \"{}\"", file.display());
    let code = RealPlatform.exec(&command, b"").unwrap();
    let written = std::fs::read_to_string(&file);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 0);
    assert_eq!(written.unwrap().trim(), "done");
}

/// UC: UC-CLI-074
#[test]
fn exec_returns_the_exit_code_of_the_command() {
    assert_eq!(RealPlatform.exec("exit 7", b"body").unwrap(), 7);
}
