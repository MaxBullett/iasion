//! The license notices of the crates compiled into the server (ADR-0054, decisions 4
//! to 6). The frontend's are written by a Vite plugin in the same format
//! (`web/licenseNotices.ts`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::cargo_binary;

const HEADER: &str = "Third-party software in the server of Iasion: the crates compiled into it,
and the license and notice files they ship. Each text is written once, under
the crates that ship it.";

/// A third-party package and the texts of its license and notice files, in file name
/// order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub texts: Vec<String>,
}

/// `cargo xtask notices <file>`: writes the notices of the crates in the normal
/// dependency graph of `iasion-server`, for the platform it runs on. In the image
/// build, that is the image's.
pub fn write(args: &[String]) -> Result<(), String> {
    let [out] = args else {
        return Err("usage: cargo xtask notices <file>".into());
    };
    let packages = packages()?;
    let notices = format(HEADER, &packages)?;
    let out = Path::new(out);
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("notices: {error}"))?;
    }
    fs::write(out, notices).map_err(|error| format!("notices: {}: {error}", out.display()))?;
    println!("notices: {} crates, in {}", packages.len(), out.display());
    Ok(())
}

/// The third-party crates `iasion-server` is built from, with their files.
fn packages() -> Result<Vec<Package>, String> {
    let tree = cargo_output(&[
        "tree",
        "--locked",
        "--package",
        "iasion-server",
        "--edges",
        "normal",
        "--prefix",
        "none",
        "--no-dedupe",
        "--format",
        "{p}",
    ])?;
    let metadata = cargo_output(&["metadata", "--format-version", "1", "--locked"])?;
    let directories = third_party_directories(&metadata)?;
    let mut packages = Vec::new();
    let mut missing = Vec::new();
    for (name, version) in tree_packages(&tree)? {
        // Workspace members are Iasion itself.
        let Some(directory) = directories.get(&(name.clone(), version.clone())) else {
            continue;
        };
        let texts = license_texts(directory)?;
        if texts.is_empty() {
            missing.push(format!("{name} {version}"));
        }
        packages.push(Package {
            name,
            version,
            texts,
        });
    }
    if missing.is_empty() {
        Ok(packages)
    } else {
        Err(format!(
            "notices: crates without a license file (ADR-0054, decision 6):\n  {}",
            missing.join("\n  ")
        ))
    }
}

fn cargo_output(args: &[&str]) -> Result<String, String> {
    let output = Command::new(cargo_binary())
        .args(args)
        .output()
        .map_err(|error| format!("cargo {}: {error}", args[0]))?;
    if !output.status.success() {
        return Err(format!(
            "cargo {} failed:\n{}",
            args[0],
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| format!("cargo {}: {error}", args[0]))
}

/// The distinct packages in the output of `cargo tree --prefix none --format {p}`:
/// lines such as `axum v0.8.4` or `iasion-api v0.1.0 (/src/crates/api)`.
pub fn tree_packages(tree: &str) -> Result<BTreeSet<(String, String)>, String> {
    tree.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut words = line.split_whitespace();
            match (words.next(), words.next().and_then(|v| v.strip_prefix('v'))) {
                (Some(name), Some(version)) => Ok((name.to_string(), version.to_string())),
                _ => Err(format!("cargo tree: unexpected line: {line}")),
            }
        })
        .collect()
}

/// The directory of every package that is not a workspace member, by name and
/// version, from the JSON of `cargo metadata`.
pub fn third_party_directories(json: &str) -> Result<BTreeMap<(String, String), PathBuf>, String> {
    let metadata: Value =
        serde_json::from_str(json).map_err(|error| format!("cargo metadata: {error}"))?;
    let members: BTreeSet<&str> = metadata["workspace_members"]
        .as_array()
        .ok_or("cargo metadata: no `workspace_members` array")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut directories = BTreeMap::new();
    for package in metadata["packages"]
        .as_array()
        .ok_or("cargo metadata: no `packages` array")?
    {
        let field = |name: &str| {
            package[name]
                .as_str()
                .ok_or_else(|| format!("cargo metadata: package without `{name}`"))
        };
        if members.contains(field("id")?) {
            continue;
        }
        let key = (field("name")?.to_string(), field("version")?.to_string());
        let directory = Path::new(field("manifest_path")?)
            .parent()
            .ok_or("cargo metadata: manifest path without a directory")?
            .to_path_buf();
        if directories.insert(key.clone(), directory).is_some() {
            return Err(format!(
                "cargo metadata: {} {} comes from two sources",
                key.0, key.1
            ));
        }
    }
    Ok(directories)
}

/// Whether a file at the top of a package is a license or notice file: `LICENSE*`,
/// `LICENCE*`, `UNLICENSE`, `COPYING*` or `NOTICE*`, in any case.
pub fn is_license_file(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["license", "licence", "unlicense", "copying", "notice"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// The texts of a package's license and notice files, in file name order. A matching
/// directory (`LICENSES/`) contributes its files.
fn license_texts(directory: &Path) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    for entry in read_dir(directory)? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_license_file(&name) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            let mut inner: Vec<PathBuf> = read_dir(&path)?
                .into_iter()
                .map(|entry| entry.path())
                .filter(|path| path.is_file())
                .collect();
            inner.sort();
            paths.extend(inner);
        } else if path.is_file() {
            paths.push(path);
        }
    }
    paths.sort();
    paths
        .iter()
        .map(|path| {
            fs::read(path)
                .map(|bytes| normalize(&String::from_utf8_lossy(&bytes)))
                .map_err(|error| format!("notices: {}: {error}", path.display()))
        })
        .collect()
}

fn read_dir(directory: &Path) -> Result<Vec<fs::DirEntry>, String> {
    fs::read_dir(directory)
        .and_then(Iterator::collect)
        .map_err(|error| format!("notices: {}: {error}", directory.display()))
}

/// Unix line ends, no byte order mark, no trailing spaces, no blank lines at either
/// end: so that the same text in two packages compares equal.
pub fn normalize(text: &str) -> String {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim_matches('\n')
        .to_string()
}

const RULE: &str =
    "================================================================================";
const THIN_RULE: &str =
    "--------------------------------------------------------------------------------";

/// The notices file: the header, then one entry per distinct text, under the packages
/// that ship it (ADR-0054, decision 5). Packages and entries are in name order, so the
/// same build gives the same file.
pub fn format(header: &str, packages: &[Package]) -> Result<String, String> {
    if let Some(package) = packages.iter().find(|package| package.texts.is_empty()) {
        return Err(format!(
            "notices: {} {} has no license file (ADR-0054, decision 6)",
            package.name, package.version
        ));
    }
    let mut sorted: Vec<&Package> = packages.iter().collect();
    sorted.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    sorted.dedup_by(|a, b| a.name == b.name && a.version == b.version);
    let mut entries: Vec<(&str, Vec<&Package>)> = Vec::new();
    for package in sorted {
        for text in &package.texts {
            match entries.iter_mut().find(|(known, _)| known == text) {
                Some((_, members)) => {
                    if !members.iter().any(|member| std::ptr::eq(*member, package)) {
                        members.push(package);
                    }
                }
                None => entries.push((text, vec![package])),
            }
        }
    }
    let mut out = format!("{header}\n");
    for (text, members) in entries {
        out.push_str(&format!("\n{RULE}\n\n"));
        for package in members {
            out.push_str(&format!("{} {}\n", package.name, package.version));
        }
        out.push_str(&format!("\n{THIN_RULE}\n\n{text}\n"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, version: &str, texts: &[&str]) -> Package {
        Package {
            name: name.into(),
            version: version.into(),
            texts: texts.iter().map(|text| (*text).to_string()).collect(),
        }
    }

    #[test]
    fn a_text_shared_by_packages_is_written_once_under_all_of_them() {
        let notices = format(
            "Header.",
            &[
                package("b", "1.0.0", &["Apache text"]),
                package("a", "2.0.0", &["Apache text"]),
            ],
        );
        assert_eq!(
            notices,
            Ok(format!(
                "Header.\n\n{RULE}\n\na 2.0.0\nb 1.0.0\n\n{THIN_RULE}\n\nApache text\n"
            ))
        );
    }

    #[test]
    fn different_texts_stay_apart_in_name_order() {
        let Ok(notices) = format(
            "Header.",
            &[
                package("zeta", "1.0.0", &["Copyright Zeta"]),
                package("alpha", "1.0.0", &["Copyright Alpha"]),
            ],
        ) else {
            panic!("format failed");
        };
        let alpha = notices.find("alpha 1.0.0").unwrap();
        let zeta = notices.find("zeta 1.0.0").unwrap();
        assert!(alpha < zeta);
        assert_eq!(notices.matches(RULE).count(), 2);
    }

    #[test]
    fn a_package_with_several_files_is_listed_under_each_text() {
        let notices = format(
            "Header.",
            &[
                package("a", "1.0.0", &["MIT a", "Apache"]),
                package("b", "1.0.0", &["MIT b", "Apache"]),
            ],
        );
        assert_eq!(
            notices,
            Ok(format!(
                "Header.\n\n{RULE}\n\na 1.0.0\n\n{THIN_RULE}\n\nMIT a\n\
                 \n{RULE}\n\na 1.0.0\nb 1.0.0\n\n{THIN_RULE}\n\nApache\n\
                 \n{RULE}\n\nb 1.0.0\n\n{THIN_RULE}\n\nMIT b\n"
            ))
        );
    }

    #[test]
    fn a_package_shipping_the_same_text_twice_is_listed_once_under_it() {
        let notices = format("Header.", &[package("a", "1.0.0", &["MIT", "MIT"])]);
        assert_eq!(
            notices,
            Ok(format!(
                "Header.\n\n{RULE}\n\na 1.0.0\n\n{THIN_RULE}\n\nMIT\n"
            ))
        );
    }

    #[test]
    fn a_package_listed_twice_appears_once() {
        let notices = format(
            "Header.",
            &[
                package("a", "1.0.0", &["MIT"]),
                package("a", "1.0.0", &["MIT"]),
            ],
        );
        assert_eq!(notices.map(|n| n.matches("a 1.0.0").count()), Ok(1));
    }

    #[test]
    fn a_package_without_a_license_file_fails() {
        let notices = format("Header.", &[package("bare", "0.1.0", &[])]);
        assert!(notices.is_err_and(|error| error.contains("bare 0.1.0")));
    }

    #[test]
    fn texts_are_normalized_so_that_copies_compare_equal() {
        assert_eq!(
            normalize("\u{feff}\r\nMIT License  \r\n\r\nCopyright\r\n\r\n"),
            "MIT License\n\nCopyright"
        );
    }

    #[test]
    fn license_and_notice_files_are_recognized() {
        for name in [
            "LICENSE",
            "LICENSE-MIT",
            "license-apache.txt",
            "LICENCE",
            "UNLICENSE",
            "COPYING",
            "NOTICE",
            "LICENSES",
        ] {
            assert!(is_license_file(name), "{name}");
        }
        for name in ["README.md", "Cargo.toml", "src", "build.rs"] {
            assert!(!is_license_file(name), "{name}");
        }
    }

    #[test]
    fn tree_lines_give_each_package_once() {
        let tree = "iasion-server v0.1.0 (/src/crates/server)\naxum v0.8.4\n\naxum v0.8.4\nserde_derive v1.0.228 (proc-macro)\n";
        let packages = tree_packages(tree);
        assert_eq!(
            packages,
            Ok(BTreeSet::from([
                ("axum".to_string(), "0.8.4".to_string()),
                ("iasion-server".to_string(), "0.1.0".to_string()),
                ("serde_derive".to_string(), "1.0.228".to_string()),
            ]))
        );
    }

    #[test]
    fn metadata_gives_the_directories_of_third_party_packages_only() {
        let json = r#"{
            "workspace_members": ["path+file:///src/crates/server#iasion-server@0.1.0"],
            "packages": [
                {"id": "path+file:///src/crates/server#iasion-server@0.1.0",
                 "name": "iasion-server", "version": "0.1.0",
                 "manifest_path": "/src/crates/server/Cargo.toml"},
                {"id": "registry+https://github.com/rust-lang/crates.io-index#axum@0.8.4",
                 "name": "axum", "version": "0.8.4",
                 "manifest_path": "/registry/axum-0.8.4/Cargo.toml"}
            ]
        }"#;
        assert_eq!(
            third_party_directories(json),
            Ok(BTreeMap::from([(
                ("axum".to_string(), "0.8.4".to_string()),
                PathBuf::from("/registry/axum-0.8.4")
            )]))
        );
    }
}
