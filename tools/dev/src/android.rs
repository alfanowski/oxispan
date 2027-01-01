//! Joins the tool to a debug app on a connected Android phone or emulator.

use std::env;
use std::process::Command;

use crate::endpoint::endpoint;

/// The start intent extra carrying `<port>:<64 lowercase hex digits>`.
const EXTRA: &str = "dev.oxispan.dev";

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

fn start_app(serial: &str, package: &str, port: u16, secret: &str) -> Result<(), String> {
    let component = format!("{package}/.MainActivity");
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
    use super::{Device, EXTRA, endpoint, pick};
    use crate::fake::{Env, expect, run_scenario as fake_run_scenario};

    const SECRET: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    fn run_scenario(
        name: &str,
        script: &str,
        expected: Result<(), &str>,
        asked: &[&str],
    ) -> String {
        fake_run_scenario(
            "adb",
            "android::tests::fake_adb_child",
            name,
            script,
            Env {
                remove: &["ANDROID_SERIAL"],
                set: &[],
            },
            expected,
            asked,
        )
    }

    #[test]
    #[ignore = "run by a fake-adb test with PATH"]
    fn fake_adb_child() {
        expect(super::join("dev.oxispan.notes", 54321, SECRET));
    }

    #[test]
    fn one_device_reverses_and_starts_without_waiting() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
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
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n dev.oxispan.notes/.MainActivity --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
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
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$1" in
  devices) printf 'List of devices attached\nemulator-5554\tdevice\n' ;;
  -s)
    case "$*" in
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
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n dev.oxispan.notes/.MainActivity --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
                "-s emulator-5554 reverse --remove tcp:54321",
            ],
        );
        assert!(!log.contains(" -W "), "{log}");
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
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n dev.oxispan.notes/.MainActivity --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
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
  -s) exit 0 ;;
esac
"#;
        run_scenario(
            "header",
            script,
            Ok(()),
            &[
                "devices",
                "-s emulator-5554 reverse tcp:54321 tcp:54321",
                "-s emulator-5554 shell am force-stop dev.oxispan.notes",
                "-s emulator-5554 shell am start -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n dev.oxispan.notes/.MainActivity --es dev.oxispan.dev 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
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
