//! Runs cargo and finds the library it made and the files it is made of.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) struct Built {
    pub(crate) library: PathBuf,
    pub(crate) dep_info: PathBuf,
}

impl Built {
    /// The cargo target directory: the debug artifact cargo named sits one level below it.
    pub(crate) fn target_dir(&self) -> Option<&Path> {
        self.library.parent()?.parent()
    }
}

pub(crate) fn build(app: &str) -> Result<Built, ()> {
    let mut child = Command::new("cargo")
        .args(["rustc", "--lib", "--crate-type", "cdylib", "-p", app])
        .arg("--message-format=json-render-diagnostics")
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|error| say!("cannot run cargo: {error}"))?;
    let mut stdout = Vec::new();
    if let Some(mut pipe) = child.stdout.take()
        && let Err(error) = pipe.read_to_end(&mut stdout)
    {
        say!("cannot read cargo's output: {error}");
        let _ = child.kill();
        let _ = child.wait();
        return Err(());
    }
    let status = child
        .wait()
        .map_err(|error| say!("cargo did not finish: {error}"))?;
    if !status.success() {
        return Err(());
    }
    let library = artifact(&stdout).ok_or_else(|| {
        say!("cargo did not name the library it built");
    })?;
    let dep_info = library.with_extension("d");
    Ok(Built { library, dep_info })
}

fn artifact(stdout: &[u8]) -> Option<PathBuf> {
    let text = String::from_utf8_lossy(stdout);
    let line = text.lines().find(|line| {
        line.contains("\"reason\":\"compiler-artifact\"") && line.contains("\"kind\":[\"cdylib\"]")
    })?;
    let (_, rest) = line.split_once("\"filenames\":[")?;
    json_string(rest).map(PathBuf::from)
}

fn json_string(text: &str) -> Option<String> {
    let mut chars = text.strip_prefix('"')?.chars();
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        out.push(ch);
                    }
                }
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::artifact;

    #[test]
    fn the_cdylib_is_found_though_other_artifacts_come_first() {
        let json = concat!(
            "{\"reason\":\"compiler-artifact\",\"kind\":[\"lib\"],\"filenames\":[\"/t/liba.rlib\"]}\n",
            "{\"reason\":\"compiler-artifact\",\"target\":{\"kind\":[\"cdylib\"]},\"kind\":[\"cdylib\"],\"filenames\":[\"/t/libnotes.dylib\"]}\n",
        );
        assert_eq!(
            artifact(json.as_bytes()),
            Some(PathBuf::from("/t/libnotes.dylib"))
        );
    }
}
