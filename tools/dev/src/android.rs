//! Joins the tool to a debug app on a connected Android phone or emulator.

use std::env;
use std::process::Command;

/// The start intent extra carrying `<port>:<64 lowercase hex digits>`.
pub(crate) const EXTRA: &str = "dev.ferrux.dev";

/// Makes the reverse port and starts `package` on the chosen device, with the endpoint in its extra.
pub(crate) fn join(package: &str, port: u16, secret: &str) -> Result<(), String> {
    let serial = choose_device()?;
    let reverse = format!("tcp:{port}");
    adb(&serial, &["reverse", &reverse, &reverse])?;
    let started = adb(&serial, &["shell", "am", "force-stop", package])
        .and_then(|_| start_app(&serial, package, port, secret));
    if started.is_err() {
        let _ = adb(&serial, &["reverse", "--remove", &reverse]);
    }
    started
}

/// Runs one adb command against `serial`, and returns its output.
fn adb(serial: &str, words: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("adb")
        .arg("-s")
        .arg(serial)
        .args(words)
        .output()
        .map_err(|error| format!("cannot run adb: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() || stdout.contains("Error:") || stderr.contains("Error:") {
        let said = if stdout.contains("Error:") {
            stdout.trim()
        } else if !stderr.trim().is_empty() {
            stderr.trim()
        } else {
            stdout.trim()
        };
        let said = if said.is_empty() {
            format!("adb {} failed", words.join(" "))
        } else {
            format!("adb {} failed: {said}", words.join(" "))
        };
        return Err(said);
    }
    Ok(output.stdout)
}

fn devices() -> Result<(Vec<String>, Vec<String>), String> {
    let output = Command::new("adb")
        .arg("devices")
        .output()
        .map_err(|error| format!("cannot run adb: {error}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(format!("adb devices failed: {said}"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut ready = Vec::new();
    let mut unauthorized = Vec::new();
    for line in text.lines().skip(1) {
        let mut fields = line.split_whitespace();
        let (Some(serial), Some(state)) = (fields.next(), fields.next()) else {
            continue;
        };
        match state {
            "device" => ready.push(serial.to_owned()),
            "unauthorized" => unauthorized.push(serial.to_owned()),
            _ => {}
        }
    }
    Ok((ready, unauthorized))
}

/// The one connected device, or the name in `ANDROID_SERIAL`.
pub(crate) fn choose_device() -> Result<String, String> {
    let (ready, unauthorized) = devices()?;
    let chosen = env::var("ANDROID_SERIAL")
        .ok()
        .filter(|name| !name.is_empty());
    if let Some(name) = chosen.as_deref() {
        if unauthorized.iter().any(|serial| serial == name) {
            return Err(unauthorized_sentence(&[name.to_owned()]));
        }
        return pick(&ready, Some(name));
    }
    if ready.is_empty() && !unauthorized.is_empty() {
        return Err(unauthorized_sentence(&unauthorized));
    }
    pick(&ready, None)
}

fn unauthorized_sentence(serials: &[String]) -> String {
    if serials.len() == 1 {
        format!(
            "Android device {} is unauthorized; accept the debugging prompt on the phone",
            serials[0]
        )
    } else {
        format!(
            "Android devices {} are unauthorized; accept the debugging prompt on the phones",
            serials.join(", ")
        )
    }
}

/// Picks the one device among `serials`, or the one `ANDROID_SERIAL` names.
pub(crate) fn pick(serials: &[String], chosen: Option<&str>) -> Result<String, String> {
    if let Some(chosen) = chosen {
        if serials.iter().any(|serial| serial == chosen) {
            return Ok(chosen.to_owned());
        }
        return Err(format!(
            "ANDROID_SERIAL names {chosen}, which is not a connected device"
        ));
    }
    match serials {
        [] => Err("no Android device or emulator is connected".to_owned()),
        [only] => Ok(only.clone()),
        many => Err(format!(
            "{} Android devices are connected; set ANDROID_SERIAL to choose one of: {}",
            many.len(),
            many.join(", ")
        )),
    }
}

/// The extra's value: the port and the secret, in the one form the app reads.
pub(crate) fn extra(port: u16, secret: &str) -> String {
    format!("{port}:{secret}")
}

fn start_app(serial: &str, package: &str, port: u16, secret: &str) -> Result<(), String> {
    let component = format!("{package}/.MainActivity");
    let value = extra(port, secret);
    adb(
        serial,
        &[
            "shell",
            "am",
            "start",
            "-a",
            "android.intent.action.MAIN",
            "-c",
            "android.intent.category.LAUNCHER",
            "-n",
            &component,
            "--es",
            EXTRA,
            &value,
        ],
    )?;
    eprintln!("ferrux dev: started {package} on {serial}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{EXTRA, extra, pick};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    const SECRET: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    struct FakeAdb {
        bin: PathBuf,
        log: PathBuf,
    }

    impl FakeAdb {
        fn new(name: &str, script: &str) -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let bin = std::env::temp_dir().join(format!(
                "ferrux-fake-adb-{name}-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&bin);
            fs::create_dir_all(&bin).expect("a directory");
            let adb = bin.join("adb");
            fs::write(&adb, script).expect("writes adb");
            let mut permissions = fs::metadata(&adb).expect("metadata").permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(&adb, permissions).expect("executable");
            let log = bin.join("asked");
            Self { bin, log }
        }

        fn path(&self) -> String {
            let old = std::env::var("PATH").unwrap_or_default();
            format!("{}:{old}", self.bin.display())
        }

        fn log(&self) -> String {
            fs::read_to_string(&self.log).unwrap_or_default()
        }
    }

    impl Drop for FakeAdb {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.bin);
        }
    }

    /// Runs the child test with a fake `adb` first in PATH, then checks what adb was asked.
    fn run_scenario(
        name: &str,
        script: &str,
        expected: Result<(), &str>,
        asked: &[&str],
    ) -> String {
        let fake = FakeAdb::new(name, script);
        let mut command = Command::new(std::env::current_exe().expect("the test binary"));
        command
            .args([
                "--exact",
                "android::tests::fake_adb_child",
                "--ignored",
                "--nocapture",
            ])
            .env("PATH", fake.path())
            .env("FAKE_ADB_LOG", &fake.log)
            .env_remove("ANDROID_SERIAL");
        match expected {
            Ok(()) => {
                command.env("FAKE_ADB_EXPECT", "ok");
            }
            Err(says) => {
                command
                    .env("FAKE_ADB_EXPECT", "err")
                    .env("FAKE_ADB_SAYS", says);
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

    #[test]
    #[ignore = "run by a fake-adb test with PATH"]
    fn fake_adb_child() {
        let result = super::join("dev.ferrux.notes", 54321, SECRET);
        if std::env::var("FAKE_ADB_EXPECT")
            .expect("the expectation")
            .as_str()
            == "ok"
        {
            assert!(result.is_ok(), "{result:?}");
        } else {
            let says = std::env::var("FAKE_ADB_SAYS").expect("the sentence");
            let error = result.expect_err("a failure");
            assert!(error.contains(&says), "{error:?} has no {says:?}");
        }
    }

    #[test]
    fn one_device_reverses_and_starts_without_waiting() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_ADB_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s) exit 0 ;;
esac
"#;
        let log = run_scenario(
            "one",
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.ferrux.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n dev.ferrux.notes/.MainActivity --es dev.ferrux.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
        assert!(!log.contains(" -W "), "{log}");
        assert_eq!(extra(54321, SECRET), format!("54321:{SECRET}"));
        assert_eq!(EXTRA, "dev.ferrux.dev");
    }

    #[test]
    fn no_device_is_a_sentence() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_ADB_LOG"
printf 'List of devices attached\n'
"#;
        let log = run_scenario(
            "none",
            script,
            Err("no Android device or emulator is connected"),
            &["devices"],
        );
        assert_eq!(log.trim(), "devices");
    }

    #[test]
    fn two_devices_need_android_serial() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_ADB_LOG"
printf 'List of devices attached\nemulator-5554\tdevice\nR58M\tdevice\n'
"#;
        let log = run_scenario("two", script, Err("ANDROID_SERIAL"), &["devices"]);
        assert_eq!(log.trim(), "devices");
    }

    #[test]
    fn an_unauthorized_device_is_named() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_ADB_LOG"
printf 'List of devices attached\nR58M\tunauthorized\n'
"#;
        let log = run_scenario(
            "unauthorized",
            script,
            Err("R58M is unauthorized"),
            &["devices"],
        );
        assert_eq!(log.trim(), "devices");
    }

    #[test]
    fn a_refused_reverse_stops_before_the_app() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_ADB_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *reverse*) printf 'adb: error: cannot bind listener\n' >&2; exit 1 ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        let log = run_scenario(
            "reverse",
            script,
            Err("cannot bind listener"),
            &["devices", "-s emulator-5554 reverse tcp:54321 tcp:54321"],
        );
        assert!(!log.contains("force-stop"), "{log}");
        assert!(!log.contains("am start"), "{log}");
    }

    #[test]
    fn an_am_start_error_with_exit_zero_is_a_failure() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_ADB_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *"am start"*)
        printf 'Error: Activity class {dev.ferrux.notes/.MainActivity} does not exist.\n'
        exit 0 ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        let log = run_scenario(
            "start-error",
            script,
            Err("Error: Activity class"),
            &[
                "devices",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.ferrux.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n dev.ferrux.notes/.MainActivity --es dev.ferrux.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
                "-s emulator-5554 reverse --remove tcp:54321",
            ],
        );
        assert!(!log.contains(" -W "), "{log}");
    }

    #[test]
    fn more_than_one_device_needs_android_serial() {
        let one = vec!["emulator-5554".to_owned()];
        let two = vec!["emulator-5554".to_owned(), "R58M".to_owned()];
        assert_eq!(pick(&one, None), Ok("emulator-5554".into()));
        let sentence = pick(&two, None).expect_err("two devices are refused");
        assert!(sentence.contains("ANDROID_SERIAL"), "{sentence}");
        assert_eq!(pick(&two, Some("R58M")), Ok("R58M".into()));
        assert!(pick(&two, Some("gone")).is_err());
        assert!(pick(&[], None).is_err());
    }
}
