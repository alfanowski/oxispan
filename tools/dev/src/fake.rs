//! A fake external command for tests, with a log of what it was asked.

#[cfg(test)]
use std::fs;
#[cfg(test)]
use std::os::unix::fs::PermissionsExt;
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::process::Command;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(test)]
static NEXT: AtomicU64 = AtomicU64::new(0);

/// A directory on PATH holding a fake executable and the file it logs to.
#[cfg(test)]
pub(crate) struct FakeTool {
    bin: PathBuf,
    log: PathBuf,
}

#[cfg(test)]
impl FakeTool {
    pub(crate) fn new(program: &str, name: &str, script: &str) -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let bin = std::env::temp_dir().join(format!(
            "oxispan-fake-{program}-{name}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&bin);
        fs::create_dir_all(&bin).expect("a directory");
        let executable = bin.join(program);
        fs::write(&executable, script).expect("writes the fake command");
        let mut permissions = fs::metadata(&executable).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&executable, permissions).expect("executable");
        let log = bin.join("asked");
        Self { bin, log }
    }

    pub(crate) fn path(&self) -> String {
        let old = std::env::var("PATH").unwrap_or_default();
        format!("{}:{old}", self.bin.display())
    }

    pub(crate) fn log(&self) -> String {
        fs::read_to_string(&self.log).unwrap_or_default()
    }
}

#[cfg(test)]
impl Drop for FakeTool {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.bin);
    }
}

/// What the child test's environment changes for one scenario.
#[cfg(test)]
#[derive(Clone, Copy)]
pub(crate) struct Env<'a> {
    pub(crate) remove: &'a [&'a str],
    pub(crate) set: &'a [(&'a str, &'a str)],
}

/// Runs the child test with a fake tool first in PATH, then checks the log.
#[cfg(test)]
pub(crate) fn run_scenario(
    program: &str,
    child: &str,
    name: &str,
    script: &str,
    env: Env<'_>,
    expected: Result<(), &str>,
    asked: &[&str],
) -> String {
    let fake = FakeTool::new(program, name, script);
    let mut command = Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args(["--exact", child, "--ignored", "--nocapture"])
        .env("PATH", fake.path())
        .env("FAKE_LOG", &fake.log);
    for name in env.remove {
        command.env_remove(name);
    }
    command.envs(env.set.iter().copied());
    match expected {
        Ok(()) => {
            command.env("FAKE_EXPECT", "ok");
        }
        Err(says) => {
            command.env("FAKE_EXPECT", "err").env("FAKE_SAYS", says);
        }
    }
    let output = command.output().expect("runs the test binary");
    assert!(
        output.status.success(),
        "{name} child failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let log = fake.log();
    for line in asked {
        assert!(
            log.lines().any(|entry| entry == *line),
            "{name}: expected {line:?} in:\n{log}"
        );
    }
    log
}

/// What a child test expects from the scenario that ran it.
#[cfg(test)]
pub(crate) fn expect(result: Result<(), String>) {
    if std::env::var("FAKE_EXPECT")
        .expect("the expectation")
        .as_str()
        == "ok"
    {
        assert!(result.is_ok(), "{result:?}");
    } else {
        let says = std::env::var("FAKE_SAYS").expect("the sentence");
        let error = result.expect_err("a failure");
        assert!(error.contains(&says), "{error:?} has no {says:?}");
    }
}
