//! Joins the tool to a debug app on a connected Android phone or emulator.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::endpoint::endpoint;

/// The start intent extra carrying `<port>:<64 lowercase hex digits>`.
const EXTRA: &str = "dev.oxispan.dev";

/// The start of the file that remembers one reverse port per serial and package.
const STATE_PREFIX: &str = "oxispan-dev-reverse-";

/// Makes the reverse port and starts `package` on the chosen device, with the endpoint in its extra.
pub(crate) fn join(package: &str, port: u16, secret: &str, target: &Path) -> Result<(), String> {
    let serial = choose_device()?;
    let component = launched(&serial, package)?;
    let state = state_path(target, &serial, package);
    if let Some(old) = read_port(&state) {
        let _ = adb(&serial, &["reverse", "--remove", &format!("tcp:{old}")]);
    }
    let reverse = format!("tcp:{port}");
    adb(&serial, &["reverse", &reverse, &reverse])?;
    let _ = fs::write(&state, port.to_string());
    let started = adb(&serial, &["shell", "am", "force-stop", package])
        .and_then(|_| start_app(&serial, package, &component, port, secret));
    if started.is_err() {
        let _ = adb(&serial, &["reverse", "--remove", &reverse]);
        let _ = fs::remove_file(&state);
    }
    started
}

fn failed_output(text: &str) -> bool {
    text.contains("Error:") || text.contains("Warning: Activity not started")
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
    if !output.status.success() || failed_output(&stdout) || failed_output(&stderr) {
        let said = if failed_output(&stdout) {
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

struct Device {
    serial: String,
    state: String,
}

fn devices() -> Result<Vec<Device>, String> {
    let output = Command::new("adb")
        .arg("devices")
        .output()
        .map_err(|error| format!("cannot run adb: {error}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(format!("adb devices failed: {said}"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut devices = Vec::new();
    let mut lines = text.lines();
    if !lines.any(|line| line.trim() == "List of devices attached") {
        return Ok(devices);
    }
    for line in lines {
        let mut words = line.split_whitespace();
        let (Some(serial), Some(first)) = (words.next(), words.next()) else {
            continue;
        };
        let state = if first == "no" {
            if words.next() != Some("permissions") {
                continue;
            }
            "no permissions"
        } else if words.next().is_some() {
            continue;
        } else {
            first
        };
        devices.push(Device {
            serial: serial.to_owned(),
            state: state.to_owned(),
        });
    }
    Ok(devices)
}

/// The one connected device, or the name in `ANDROID_SERIAL`.
fn choose_device() -> Result<String, String> {
    let devices = devices()?;
    let chosen = env::var("ANDROID_SERIAL")
        .ok()
        .filter(|name| !name.is_empty());
    pick(&devices, chosen.as_deref())
}

fn ready(device: &Device) -> Result<String, String> {
    if device.state == "device" {
        return Ok(device.serial.clone());
    }
    let sentence = if device.state == "unauthorized" {
        format!(
            "Android device {} is unauthorized; accept the debugging prompt on the phone",
            device.serial
        )
    } else {
        format!(
            "Android device {} is {}, not ready; fix the connection or unplug it",
            device.serial, device.state
        )
    };
    Err(sentence)
}

/// Picks the one device among `devices`, or the one `ANDROID_SERIAL` names.
fn pick(devices: &[Device], chosen: Option<&str>) -> Result<String, String> {
    if let Some(chosen) = chosen {
        let Some(device) = devices.iter().find(|device| device.serial == chosen) else {
            return Err(format!(
                "ANDROID_SERIAL names {chosen}, which is not a connected device"
            ));
        };
        return ready(device);
    }
    match devices {
        [] => Err("no Android device or emulator is connected".to_owned()),
        [only] => ready(only),
        many => {
            let names: Vec<&str> = many.iter().map(|device| device.serial.as_str()).collect();
            Err(format!(
                "{} Android devices are connected; set ANDROID_SERIAL to choose one of: {}",
                many.len(),
                names.join(", ")
            ))
        }
    }
}

/// Asks the phone for the first activity its launcher shows for `package`, the one Android's own
/// `getLaunchIntentForPackage` takes. Asking for the only one fails when a debug library adds an icon.
fn launched(serial: &str, package: &str) -> Result<String, String> {
    let output = adb(
        serial,
        &[
            "shell",
            "cmd",
            "package",
            "query-activities",
            "--brief",
            "-a",
            "android.intent.action.MAIN",
            "-c",
            "android.intent.category.LAUNCHER",
            package,
        ],
    )?;
    String::from_utf8_lossy(&output)
        .lines()
        .find_map(|line| component(line.trim(), package))
        .map(str::to_owned)
        .ok_or_else(|| {
            format!(
                "{package} is not on {serial} or has nothing its launcher can open; install its debug build"
            )
        })
}

/// Takes a line only when it names a class of `package`, safe to pass to the phone's shell.
fn component<'a>(line: &'a str, package: &str) -> Option<&'a str> {
    let class = line.strip_prefix(package)?.strip_prefix('/')?;
    if class.is_empty()
        || !class
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '$'))
    {
        return None;
    }
    Some(line)
}

/// One file per serial and package, named only with characters every file system accepts.
fn state_path(target: &Path, serial: &str, package: &str) -> PathBuf {
    let mut name = String::from(STATE_PREFIX);
    hex(&mut name, serial.as_bytes());
    name.push('-');
    hex(&mut name, package.as_bytes());
    target.join(name)
}

fn hex(out: &mut String, bytes: &[u8]) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    for &byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)] as char);
        out.push(DIGITS[usize::from(byte & 0x0f)] as char);
    }
}

fn read_port(path: &Path) -> Option<u16> {
    let text = fs::read_to_string(path).ok()?;
    text.trim().parse().ok()
}

fn start_app(
    serial: &str,
    package: &str,
    component: &str,
    port: u16,
    secret: &str,
) -> Result<(), String> {
    // The phone's shell would expand the `$` of a nested class.
    let component = format!("'{component}'");
    let value = endpoint(port, secret);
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
    eprintln!("oxispan dev: started {package} on {serial}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{Device, EXTRA, component, endpoint, pick, state_path};
    use crate::fake::{Env, expect, run_scenario as fake_run_scenario};

    const SECRET: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const PACKAGE: &str = "dev.oxispan.notes";
    const SERIAL: &str = "emulator-5554";

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "oxispan-android-{name}-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("a scratch target directory");
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn run_in(
        name: &str,
        target: &Path,
        package: &str,
        script: &str,
        expected: Result<(), &str>,
        asked: &[&str],
    ) -> String {
        let target = target.to_str().expect("the target directory is UTF-8");
        let log = fake_run_scenario(
            "adb",
            "android::tests::fake_adb_child",
            name,
            script,
            Env {
                remove: &["ANDROID_SERIAL"],
                set: &[("FAKE_PACKAGE", package), ("FAKE_TARGET", target)],
            },
            expected,
            asked,
        );
        let actual: Vec<&str> = log.lines().collect();
        assert_eq!(actual, asked, "{name}: the adb calls and their order");
        log
    }

    fn run_scenario(
        name: &str,
        script: &str,
        expected: Result<(), &str>,
        asked: &[&str],
    ) -> String {
        let target = Scratch::new(name);
        run_in(name, &target.0, PACKAGE, script, expected, asked)
    }

    #[test]
    #[ignore = "run by a fake-adb test with PATH"]
    fn fake_adb_child() {
        let package = std::env::var("FAKE_PACKAGE").expect("the package");
        let target = PathBuf::from(std::env::var("FAKE_TARGET").expect("the target directory"));
        expect(super::join(&package, 54321, SECRET, &target));
    }

    #[test]
    fn one_device_reverses_and_starts_without_waiting() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        let log = run_scenario(
            "one",
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
        assert!(!log.contains(" -W "), "{log}");
        assert_eq!(endpoint(54321, SECRET), format!("54321:{SECRET}"));
        assert_eq!(EXTRA, "dev.oxispan.dev");
    }

    #[test]
    fn no_device_is_a_sentence() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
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
printf '%s\n' "$*" >> "$FAKE_LOG"
printf 'List of devices attached\nemulator-5554\tdevice\nR58M\tdevice\n'
"#;
        let log = run_scenario("two", script, Err("ANDROID_SERIAL"), &["devices"]);
        assert_eq!(log.trim(), "devices");
    }

    #[test]
    fn an_unauthorized_device_is_named() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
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
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *reverse*) printf 'adb: error: cannot bind listener\n' >&2; exit 1 ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        let log = run_scenario(
            "reverse",
            script,
            Err("cannot bind listener"),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
            ],
        );
        assert!(!log.contains("force-stop"), "{log}");
        assert!(!log.contains("am start"), "{log}");
    }

    #[test]
    fn an_am_start_error_with_exit_zero_is_a_failure() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *"am start"*)
        printf 'Error: Activity class {dev.oxispan.notes/.MainActivity} does not exist.\n'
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
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
                "-s emulator-5554 reverse --remove tcp:54321",
            ],
        );
        assert!(!log.contains(" -W "), "{log}");
    }

    #[test]
    fn a_suffixed_package_starts_its_real_activity() {
        let package = "com.example.notes.debug";
        let target = Scratch::new("suffixed");
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*)
        printf 'priority=0 preferredOrder=0\n\ncom.example.notes.debug/com.example.notes.MainActivity\n\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        run_in(
            "suffixed",
            &target.0,
            package,
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER com.example.notes.debug",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop com.example.notes.debug",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'com.example.notes.debug/com.example.notes.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
        let state = fs::read_to_string(state_path(&target.0, SERIAL, package)).expect("the state");
        assert_eq!(state.trim(), "54321");
    }

    #[test]
    fn a_nested_activity_is_quoted_for_the_phones_shell() {
        let package = "com.example.notes.debug";
        let target = Scratch::new("nested");
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*)
        printf 'com.example.notes.debug/com.example.notes.MainActivity$Nested\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        run_in(
            "nested",
            &target.0,
            package,
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER com.example.notes.debug",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop com.example.notes.debug",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'com.example.notes.debug/com.example.notes.MainActivity$Nested' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
    }

    #[test]
    fn the_first_of_two_icons_is_opened() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*)
        printf '2 activities found:\n  Activity #0:\n    priority=0 preferredOrder=0\n    dev.oxispan.notes/.MainActivity\n'
        printf '  Activity #1:\n    priority=0 preferredOrder=0\n    dev.oxispan.notes/leakcanary.internal.Launcher\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        run_scenario(
            "two-icons",
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
    }

    #[test]
    fn a_phone_that_does_not_answer_says_its_own_reason() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s) printf 'adb: device offline\n' >&2; exit 1 ;;
esac
"#;
        run_scenario(
            "offline",
            script,
            Err("adb: device offline"),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
            ],
        );
    }

    #[test]
    fn no_activity_found_is_the_install_sentence() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s) printf 'No activity found\n' ;;
esac
"#;
        run_scenario(
            "no-activity",
            script,
            Err(
                "dev.oxispan.notes is not on emulator-5554 or has nothing its launcher can open; install its debug build",
            ),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
            ],
        );
    }

    #[test]
    fn a_component_of_another_package_is_refused() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s) printf 'com.example.other/com.example.other.MainActivity\n' ;;
esac
"#;
        run_scenario(
            "other-package",
            script,
            Err("not on emulator-5554 or has nothing its launcher can open"),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
            ],
        );
    }

    #[test]
    fn a_wrong_package_opens_no_port_and_stops_nothing() {
        let package = "com.example.missing";
        let target = Scratch::new("wrong-package");
        let state = state_path(&target.0, SERIAL, package);
        fs::write(&state, "45678").expect("an old port");
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s) printf 'No activity found\n' ;;
esac
"#;
        let log = run_in(
            "wrong-package",
            &target.0,
            package,
            script,
            Err("install its debug build"),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER com.example.missing",
            ],
        );
        assert!(!log.contains("reverse"), "{log}");
        assert!(!log.contains("force-stop"), "{log}");
        assert!(!log.contains("am start"), "{log}");
        assert_eq!(fs::read_to_string(&state).expect("the old state"), "45678");
    }

    #[test]
    fn an_old_port_is_removed_before_the_new_one() {
        let target = Scratch::new("old-port");
        let state = state_path(&target.0, SERIAL, PACKAGE);
        fs::write(&state, "45678\n").expect("an old port");
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        run_in(
            "old-port",
            &target.0,
            PACKAGE,
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse --remove tcp:45678",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
        let state = fs::read_to_string(&state).expect("the new state");
        assert_eq!(state.trim(), "54321");
    }

    #[test]
    fn a_port_we_did_not_open_is_left_alone() {
        let target = Scratch::new("other-port");
        let other = state_path(&target.0, SERIAL, "com.example.other");
        fs::write(&other, "45678").expect("another package's port");
        let other_device = state_path(&target.0, "R58M", PACKAGE);
        fs::write(&other_device, "45679").expect("another device's port");
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        let log = run_in(
            "other-port",
            &target.0,
            PACKAGE,
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
        assert!(!log.contains("--remove"), "{log}");
        assert_eq!(
            fs::read_to_string(&other).expect("the other package"),
            "45678"
        );
        assert_eq!(
            fs::read_to_string(&other_device).expect("the other device"),
            "45679"
        );
    }

    #[test]
    fn a_broken_file_means_nothing_to_remove() {
        let target = Scratch::new("broken-file");
        let state = state_path(&target.0, SERIAL, PACKAGE);
        fs::write(&state, "not a port\n").expect("a broken file");
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        let log = run_in(
            "broken-file",
            &target.0,
            PACKAGE,
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
        assert!(!log.contains("--remove"), "{log}");
        let state = fs::read_to_string(&state).expect("the new state");
        assert_eq!(state.trim(), "54321");
    }

    #[test]
    fn a_removal_that_fails_still_opens_the_new_port() {
        let target = Scratch::new("removal-fails");
        let state = state_path(&target.0, SERIAL, PACKAGE);
        fs::write(&state, "45678").expect("an old port");
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *"reverse --remove"*)
        printf 'adb: error: cannot remove listener\n' >&2
        exit 1 ;;
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        run_in(
            "removal-fails",
            &target.0,
            PACKAGE,
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse --remove tcp:45678",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
        let state = fs::read_to_string(&state).expect("the new state");
        assert_eq!(state.trim(), "54321");
    }

    #[test]
    fn a_failed_start_leaves_neither_port_nor_file() {
        let target = Scratch::new("failed-start");
        let state = state_path(&target.0, SERIAL, PACKAGE);
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *"am start"*)
        printf 'Error: Activity class {dev.oxispan.notes/.MainActivity} does not exist.\n'
        exit 0 ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        run_in(
            "failed-start",
            &target.0,
            PACKAGE,
            script,
            Err("Error: Activity class"),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
                "-s emulator-5554 reverse --remove tcp:54321",
            ],
        );
        assert!(!state.exists(), "the state file was left behind");
    }

    #[test]
    fn a_failed_write_is_not_an_error() {
        let target = Scratch::new("failed-write");
        let missing = target.0.join("missing");
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        run_in(
            "failed-write",
            &missing,
            PACKAGE,
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
    }

    #[test]
    fn a_component_needs_this_package_and_a_safe_class_name() {
        assert_eq!(component("a.b/c.D$E_1", "a.b"), Some("a.b/c.D$E_1"));
        assert_eq!(
            component("a.b/.MainActivity", "a.b"),
            Some("a.b/.MainActivity")
        );
        for bad in [
            "a.b/",
            "a.b/c D",
            "a.b/c;rm",
            "ab/c",
            "a.b/c/d",
            "No activity found",
        ] {
            assert_eq!(component(bad, "a.b"), None, "{bad}");
        }
    }

    #[test]
    fn a_state_file_is_named_safely_for_any_serial_and_package() {
        let first = state_path(Path::new("/t"), "192.168.1.5:5555", PACKAGE);
        let second = state_path(Path::new("/t"), "adb-XX._adb-tls-connect._tcp", PACKAGE);
        let third = state_path(
            Path::new("/t"),
            "192.168.1.5:5555",
            "dev.oxispan.notes.debug",
        );
        assert_ne!(first, second);
        assert_ne!(first, third);
        for path in [&first, &second, &third] {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .expect("a file name");
            assert!(
                name.chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-')),
                "{name}"
            );
        }
    }

    #[test]
    fn more_than_one_device_needs_android_serial() {
        let one = vec![device("emulator-5554", "device")];
        let two = vec![device("emulator-5554", "device"), device("R58M", "offline")];
        assert_eq!(pick(&one, None), Ok("emulator-5554".into()));
        let sentence = pick(&two, None).expect_err("two devices are refused");
        assert!(sentence.contains("ANDROID_SERIAL"), "{sentence}");
        assert_eq!(
            pick(&two, Some("emulator-5554")),
            Ok("emulator-5554".into())
        );
        assert!(pick(&two, Some("gone")).is_err());
        assert!(pick(&[], None).is_err());
    }

    fn device(serial: &str, state: &str) -> Device {
        Device {
            serial: serial.to_owned(),
            state: state.to_owned(),
        }
    }

    #[test]
    fn a_device_that_is_not_ready_is_named_with_its_state() {
        for state in ["unauthorized", "offline", "no permissions"] {
            let error = pick(&[device("R58M", state)], None).expect_err("a device not ready");
            assert!(error.contains(&format!("R58M is {state}")), "{error}");
            let chosen = pick(&[device("R58M", state)], Some("R58M"))
                .expect_err("a chosen device not ready");
            assert!(chosen.contains(&format!("R58M is {state}")), "{chosen}");
        }
    }

    #[test]
    fn a_warning_activity_not_started_with_exit_zero_is_a_failure() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *"am start"*)
        printf 'Warning: Activity not started, its current task has been brought to the front.\n'
        exit 0 ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        let log = run_scenario(
            "start-warning",
            script,
            Err("Warning: Activity not started"),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
                "-s emulator-5554 reverse --remove tcp:54321",
            ],
        );
        assert!(!log.contains("started dev.oxispan.notes"), "{log}");
    }

    #[test]
    fn a_device_line_before_the_header_or_with_extra_words_is_not_a_device() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'warning: checking\nerror: device\nList of devices attached\nerror: device offline\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
      *query-activities*) printf 'dev.oxispan.notes/.MainActivity\n' ;;
      *) exit 0 ;;
    esac ;;
esac
"#;
        run_scenario(
            "header",
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 shell cmd package query-activities --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER dev.oxispan.notes",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n 'dev.oxispan.notes/.MainActivity' --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            ],
        );
    }

    #[test]
    fn a_second_device_of_any_state_needs_android_serial() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\nR58M\toffline\n' ;;
  -s) exit 0 ;;
esac
"#;
        let log = run_scenario("two-any", script, Err("ANDROID_SERIAL"), &["devices"]);
        assert_eq!(log.trim(), "devices");
    }

    #[test]
    fn an_offline_device_is_named_with_its_state() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nR58M\toffline\n' ;;
  -s) exit 0 ;;
esac
"#;
        let log = run_scenario("offline", script, Err("R58M is offline"), &["devices"]);
        assert_eq!(log.trim(), "devices");
    }

    #[test]
    fn no_permissions_is_named_with_its_state() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nR58M\tno permissions (user in plugdev group); see https://example.invalid\n' ;;
  -s) exit 0 ;;
esac
"#;
        let log = run_scenario(
            "permissions",
            script,
            Err("R58M is no permissions"),
            &["devices"],
        );
        assert_eq!(log.trim(), "devices");
    }
}
