use super::*;

/// UC: UC-CLI-075
#[test]
fn versions_compare_as_the_releases_do() {
    let key = |v| version_key(v).unwrap();
    assert!(key("0.3.10") > key("0.3.9"));
    assert!(key("0.3.10-rc.2") > key("0.3.10-rc.1"));
    assert!(key("0.3.10") > key("0.3.10-rc.9"));
    assert!(key("0.3.10-rc.1") > key("0.3.9"));
    for bad in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "1.2.x",
        "1.2.3-beta",
        "+1.2.3",
        "1.2.3/../x",
    ] {
        assert_eq!(version_key(bad), None, "{bad}");
    }
}

/// UC: UC-CLI-075
#[test]
fn each_system_gets_its_own_file() {
    let file = |os, arch| target(os, arch).map(|t| asset("1.2.3", &t));
    assert_eq!(
        file(Os::Windows, "x86_64").as_deref(),
        Some("taba-cli-1.2.3-x86_64-pc-windows-msvc.exe")
    );
    assert_eq!(
        file(Os::MacOs, "aarch64").as_deref(),
        Some("taba-cli-1.2.3-aarch64-apple-darwin")
    );
    assert_eq!(
        file(Os::Linux, "aarch64").as_deref(),
        Some("taba-cli-1.2.3-aarch64-unknown-linux-musl")
    );
    assert_eq!(file(Os::Linux, "riscv64"), None);
    let package = |kind, arch| package_asset("1.2.3", kind, arch);
    assert_eq!(package(Package::Msi, "x86_64"), "taba-cli-1.2.3-x64.msi");
    assert_eq!(package(Package::Msi, "aarch64"), "taba-cli-1.2.3-arm64.msi");
    assert_eq!(package(Package::Deb, "x86_64"), "taba-cli_1.2.3_amd64.deb");
    assert_eq!(package(Package::Deb, "aarch64"), "taba-cli_1.2.3_arm64.deb");
    assert_eq!(
        package(Package::Rpm, "aarch64"),
        "taba-cli-1.2.3-1.aarch64.rpm"
    );
}

/// UC: UC-CLI-075
#[test]
fn the_checksum_is_the_one_of_the_exact_name() {
    let sums = "AA  taba-cli-1.2.3-x.exe\nbb  taba-cli-1.2.3-x\ncc *other\n";
    assert_eq!(checksum(sums, "taba-cli-1.2.3-x").as_deref(), Some("bb"));
    assert_eq!(
        checksum(sums, "taba-cli-1.2.3-x.exe").as_deref(),
        Some("aa")
    );
    assert_eq!(checksum(sums, "other").as_deref(), Some("cc"));
    assert_eq!(checksum(sums, "missing"), None);
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
