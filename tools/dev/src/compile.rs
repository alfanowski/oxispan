//! Runs cargo and finds the library it made and the files it is made of.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// What one successful build left behind.
pub(crate) struct Built {
    /// The cdylib path from cargo's own artifact message.
    pub library: PathBuf,
    /// The dep-info file next to it.
    pub dep_info: PathBuf,
}

/// Builds the app named `app` as a cdylib. Cargo's diagnostics go straight to
/// standard error.
pub(crate) fn build(app: &str) -> Result<Built, ()> {
    let mut child = Command::new("cargo")
        .args([
            "rustc",
            "--lib",
            "--crate-type",
            "cdylib",
            "-p",
            app,
            "--message-format=json-render-diagnostics",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|error| {
            eprintln!("ferrux dev: cannot run cargo: {error}");
        })?;
    let mut stdout = Vec::new();
    if let Some(mut pipe) = child.stdout.take()
        && let Err(error) = pipe.read_to_end(&mut stdout)
    {
        eprintln!("ferrux dev: cannot read cargo's output: {error}");
        let _ = child.kill();
        let _ = child.wait();
        return Err(());
    }
    let status = child.wait().map_err(|error| {
        eprintln!("ferrux dev: cargo did not finish: {error}");
    })?;
    if !status.success() {
        return Err(());
    }
    let library = artifact(&stdout).ok_or_else(|| {
        eprintln!("ferrux dev: cargo did not name the library it built");
    })?;
    let dep_info = library.with_extension("d");
    Ok(Built { library, dep_info })
}

fn artifact(stdout: &[u8]) -> Option<PathBuf> {
    let text = String::from_utf8_lossy(stdout);
    for line in text.lines() {
        if !line.contains("\"reason\":\"compiler-artifact\"")
            || !line.contains("\"kind\":[\"cdylib\"]")
        {
            continue;
        }
        let key = "\"filenames\":[";
        let start = line.find(key)? + key.len();
        let path = json_strings(&line[start..]).into_iter().next()?;
        return Some(PathBuf::from(path));
    }
    None
}

fn json_strings(text: &str) -> Vec<String> {
    let mut strings = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '"' {
            if ch == ']' {
                break;
            }
            continue;
        }
        let mut out = String::new();
        while let Some(ch) = chars.next() {
            match ch {
                '"' => break,
                '\\' => match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\u{8}'),
                    Some('f') => out.push('\u{c}'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let hex: String = chars.by_ref().take(4).collect();
                        if let Ok(code) = u32::from_str_radix(&hex, 16)
                            && let Some(ch) = char::from_u32(code)
                        {
                            out.push(ch);
                        }
                    }
                    Some(other) => out.push(other),
                    None => break,
                },
                other => out.push(other),
            }
        }
        strings.push(out);
    }
    strings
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
