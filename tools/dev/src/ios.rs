//! Joins the tool to a debug app on one booted iOS simulator.

use std::env;
use std::process::Command;

use crate::endpoint::endpoint;

/// The environment variable that chooses among booted simulators.
const SIMULATOR: &str = "IOS_SIMULATOR";
/// The variable the app reads; `simctl launch` forwards one prefixed `SIMCTL_CHILD_` as its environment.
const APP_ENV: &str = "OXISPAN_DEV";

/// Starts `bundle` on the chosen booted simulator, with the endpoint in its environment.
pub(crate) fn join(bundle: &str, port: u16, secret: &str) -> Result<(), String> {
    let device = choose_device()?;
    let value = endpoint(port, secret);
    let words = [
        "simctl",
        "launch",
        "--terminate-running-process",
        &device.udid,
        bundle,
    ];
    let output = Command::new("xcrun")
        .args(words)
        .env(format!("SIMCTL_CHILD_{APP_ENV}"), &value)
        .output()
        .map_err(|error| format!("cannot run xcrun: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{}\nif {bundle} is not on {} yet, build it for debug and run it there once",
            failed(&words, &output),
            device.name
        ));
    }
    eprintln!("oxispan dev: started {bundle} on {}", device.udid);
    Ok(())
}

fn failed(words: &[&str], output: &std::process::Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let said = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    let asked = words.join(" ");
    if said.is_empty() {
        format!("xcrun {asked} failed")
    } else {
        format!("xcrun {asked} failed: {said}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Device {
    name: String,
    udid: String,
}

fn devices() -> Result<Vec<Device>, String> {
    let words = ["simctl", "list", "devices", "booted"];
    let output = Command::new("xcrun")
        .args(words)
        .output()
        .map_err(|error| format!("cannot run xcrun: {error}"))?;
    if !output.status.success() {
        return Err(failed(&words, &output));
    }
    Ok(parse_devices(&String::from_utf8_lossy(&output.stdout)))
}

/// Reads the iOS simulator lines of `simctl list devices booted`:
/// `    Name (UDID) (Booted)`. Names may contain parentheses, so the last two
/// parenthesised pieces are the state and the UDID. Other runtimes have their
/// own `-- ... --` subsections under `== Devices ==`.
fn parse_devices(text: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    let mut in_devices = false;
    let mut in_ios = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("==") && line.ends_with("==") {
            in_devices = line == "== Devices ==";
            in_ios = false;
            continue;
        }
        if line.starts_with("--") && line.ends_with("--") {
            in_ios = in_devices && line.starts_with("-- iOS ");
            continue;
        }
        if !in_ios {
            continue;
        }
        let Some(rest) = line.strip_suffix(')') else {
            continue;
        };
        let Some(state_open) = rest.rfind('(') else {
            continue;
        };
        if rest[state_open + 1..].trim() != "Booted" {
            continue;
        }
        let Some(head) = rest[..state_open].trim_end().strip_suffix(')') else {
            continue;
        };
        let Some(udid_open) = head.rfind('(') else {
            continue;
        };
        let name = head[..udid_open].trim();
        let udid = head[udid_open + 1..].trim();
        if name.is_empty() || udid.is_empty() {
            continue;
        }
        devices.push(Device {
            name: name.to_owned(),
            udid: udid.to_owned(),
        });
    }
    devices
}

/// The one booted simulator, or the one `IOS_SIMULATOR` names by name or UDID.
fn choose_device() -> Result<Device, String> {
    let devices = devices()?;
    let chosen = env::var(SIMULATOR).ok().filter(|name| !name.is_empty());
    pick(&devices, chosen.as_deref())
}

fn pick(devices: &[Device], chosen: Option<&str>) -> Result<Device, String> {
    if let Some(chosen) = chosen {
        let matches: Vec<&Device> = devices
            .iter()
            .filter(|device| device.udid == chosen || device.name == chosen)
            .collect();
        return match matches.as_slice() {
            [device] => Ok((*device).clone()),
            [] => Err(format!(
                "{SIMULATOR} names {chosen}, which is not a booted iOS simulator; a real iPhone cannot reach this computer's 127.0.0.1; boot it in Simulator and run again"
            )),
            _ => Err(format!(
                "{SIMULATOR} names {chosen}, which matches more than one booted iOS simulator; use its UDID"
            )),
        };
    }
    match devices {
        [] => Err(
            "no booted iOS simulator; a real iPhone cannot reach this computer's 127.0.0.1; boot one in Simulator and run again"
                .to_owned(),
        ),
        [only] => Ok(only.clone()),
        many => {
            let names: Vec<String> = many
                .iter()
                .map(|device| format!("{} ({})", device.name, device.udid))
                .collect();
            Err(format!(
                "{} iOS simulators are booted; set {SIMULATOR} to choose one of: {}",
                many.len(),
                names.join(", ")
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Device, SIMULATOR, join, parse_devices, pick};
    use crate::fake::{Env, expect, run_scenario as fake_run_scenario};

    const SECRET: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const LAUNCH: &str = "simctl launch --terminate-running-process E4728FDF-53E2-4CC9-8ECA-D5457C76B0 dev.oxispan.notes";
    const ENV_LINE: &str =
        "env 54321:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    fn run_scenario(
        name: &str,
        script: &str,
        envs: &[(&str, &str)],
        expected: Result<(), &str>,
        asked: &[&str],
    ) -> String {
        fake_run_scenario(
            "xcrun",
            "ios::tests::fake_xcrun_child",
            name,
            script,
            Env {
                remove: &[SIMULATOR],
                set: envs,
            },
            expected,
            asked,
        )
    }

    #[test]
    #[ignore = "run by a fake-xcrun test with PATH"]
    fn fake_xcrun_child() {
        expect(join("dev.oxispan.notes", 54321, SECRET));
    }

    #[test]
    fn one_booted_simulator_is_launched_with_the_secret_in_its_environment() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$2" in
  list) printf '== Devices ==\n-- iOS 27.2 --\n    iPhone 18 Pro (E4728FDF-53E2-4CC9-8ECA-D5457C76B0) (Booted) \n' ;;
  launch)
    printf 'env %s\n' "$SIMCTL_CHILD_OXISPAN_DEV" >> "$FAKE_LOG"
    printf 'dev.oxispan.notes: 1234\n'
    ;;
esac
"#;
        let log = run_scenario(
            "one",
            script,
            &[],
            Ok(()),
            &["simctl list devices booted", LAUNCH, ENV_LINE],
        );
        assert!(
            log.lines()
                .all(|line| line.starts_with("env ") || !line.contains(SECRET)),
            "{log}"
        );
        assert_eq!(
            log.lines().filter(|line| *line == LAUNCH).count(),
            1,
            "{log}"
        );
    }

    #[test]
    fn no_booted_simulator_is_a_sentence_about_a_real_iphone() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
printf '== Devices ==\n-- iOS 27.2 --\n'
"#;
        let log = run_scenario(
            "none",
            script,
            &[],
            Err("a real iPhone cannot reach this computer's 127.0.0.1"),
            &["simctl list devices booted"],
        );
        assert_eq!(log.trim(), "simctl list devices booted");
    }

    #[test]
    fn several_booted_simulators_need_ios_simulator() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
printf '== Devices ==\n-- iOS 27.2 --\n    iPhone 18 Pro (ONE) (Booted) \n    iPhone 18 Pro Max (TWO) (Booted) \n'
"#;
        let log = run_scenario(
            "two",
            script,
            &[],
            Err("IOS_SIMULATOR"),
            &["simctl list devices booted"],
        );
        assert_eq!(log.trim(), "simctl list devices booted");
    }

    #[test]
    fn ios_simulator_chooses_by_name_or_udid() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$2" in
  list) printf '== Devices ==\n-- iOS 27.2 --\n    iPhone 18 Pro (ONE) (Booted) \n    iPhone 18 Pro Max (TWO) (Booted) \n' ;;
  launch)
    printf 'env %s\n' "$SIMCTL_CHILD_OXISPAN_DEV" >> "$FAKE_LOG"
    printf 'dev.oxispan.notes: 1234\n'
    ;;
esac
"#;
        let log = run_scenario(
            "by-name",
            script,
            &[("IOS_SIMULATOR", "iPhone 18 Pro Max")],
            Ok(()),
            &[
                "simctl list devices booted",
                "simctl launch --terminate-running-process TWO dev.oxispan.notes",
            ],
        );
        assert!(!log.contains("ONE dev.oxispan.notes"), "{log}");
        let log = run_scenario(
            "by-udid",
            script,
            &[("IOS_SIMULATOR", "ONE")],
            Ok(()),
            &[
                "simctl list devices booted",
                "simctl launch --terminate-running-process ONE dev.oxispan.notes",
            ],
        );
        assert!(!log.contains("TWO dev.oxispan.notes"), "{log}");
    }

    #[test]
    fn a_named_simulator_that_is_not_booted_is_a_sentence() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
printf '== Devices ==\n-- iOS 27.2 --\n    iPhone 18 Pro (ONE) (Booted) \n'
"#;
        let log = run_scenario(
            "chosen-missing",
            script,
            &[("IOS_SIMULATOR", "Shutdown One")],
            Err("IOS_SIMULATOR names Shutdown One"),
            &["simctl list devices booted"],
        );
        assert!(!log.contains("launch"), "{log}");
    }

    #[test]
    fn a_simctl_list_failure_is_a_sentence() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
printf 'An error was encountered processing the command\n' >&2
exit 3
"#;
        let log = run_scenario(
            "list-fails",
            script,
            &[],
            Err("An error was encountered processing the command"),
            &["simctl list devices booted"],
        );
        assert_eq!(log.trim(), "simctl list devices booted");
    }

    #[test]
    fn a_simctl_launch_failure_is_a_sentence() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$2" in
  list) printf '== Devices ==\n-- iOS 27.2 --\n    iPhone 18 Pro (ONE) (Booted) \n' ;;
  launch)
    printf 'env %s\n' "$SIMCTL_CHILD_OXISPAN_DEV" >> "$FAKE_LOG"
    printf 'An error was encountered processing the command (domain=FBSOpenApplicationServiceErrorDomain)\n' >&2
    exit 1
    ;;
esac
"#;
        let log = run_scenario(
            "launch-fails",
            script,
            &[],
            Err("if dev.oxispan.notes is not on iPhone 18 Pro yet"),
            &[
                "simctl list devices booted",
                "simctl launch --terminate-running-process ONE dev.oxispan.notes",
            ],
        );
        assert!(log.contains("env "), "{log}");
    }

    #[test]
    fn the_booted_lines_are_read_to_the_name_and_udid() {
        let text = "== Devices ==\n-- iOS 27.2 --\n    iPhone 18 Pro (ONE) (Booted) \n    iPad (Pro) (TWO) (Booted)\n-- iOS 18.0 --\n    Old Phone (THREE) (Shutdown)\n-- watchOS 12.0 --\n    Apple Watch (WATCH) (Booted)\n-- tvOS 21.0 --\n    Apple TV (TV) (Booted)\n-- visionOS 3.0 --\n    Apple Vision Pro (VISION) (Booted)\n== Device Pairs ==\n-- iOS 27.2 --\n    Paired Phone (FOUR) (Booted)\n";
        assert_eq!(
            parse_devices(text),
            vec![
                Device {
                    name: "iPhone 18 Pro".into(),
                    udid: "ONE".into(),
                },
                Device {
                    name: "iPad (Pro)".into(),
                    udid: "TWO".into(),
                },
            ]
        );
    }

    #[test]
    fn a_paired_watch_is_not_a_second_ios_simulator() {
        let script = r#"#!/bin/sh
printf '%s\n' "$*" >> "$FAKE_LOG"
case "$2" in
  list) printf '== Devices ==\n-- iOS 27.2 --\n    iPhone 18 Pro (ONE) (Booted) \n-- watchOS 12.0 --\n    Apple Watch (WATCH) (Booted)\n-- visionOS 3.0 --\n    Apple Vision Pro (VISION) (Booted)\n' ;;
  launch)
    printf 'env %s\n' "$SIMCTL_CHILD_OXISPAN_DEV" >> "$FAKE_LOG"
    printf 'dev.oxispan.notes: 1234\n'
    ;;
esac
"#;
        let log = run_scenario(
            "paired",
            script,
            &[],
            Ok(()),
            &[
                "simctl list devices booted",
                "simctl launch --terminate-running-process ONE dev.oxispan.notes",
            ],
        );
        assert!(!log.contains("WATCH dev.oxispan.notes"), "{log}");
        assert!(!log.contains("VISION dev.oxispan.notes"), "{log}");
    }

    #[test]
    fn the_choice_is_one_booted_simulator_or_the_named_one() {
        let one = Device {
            name: "iPhone 18 Pro".into(),
            udid: "ONE".into(),
        };
        let two = Device {
            name: "iPhone 18 Pro Max".into(),
            udid: "TWO".into(),
        };
        assert_eq!(pick(std::slice::from_ref(&one), None), Ok(one.clone()));
        let sentence = pick(&[one.clone(), two.clone()], None).expect_err("two cannot be guessed");
        assert!(sentence.contains(SIMULATOR), "{sentence}");
        assert_eq!(
            pick(&[one.clone(), two.clone()], Some("ONE")),
            Ok(one.clone())
        );
        assert_eq!(
            pick(&[one.clone(), two.clone()], Some("iPhone 18 Pro Max")),
            Ok(two.clone())
        );
        let gone = pick(&[one], Some("gone")).expect_err("a simulator that is not booted");
        assert!(gone.contains("IOS_SIMULATOR names gone"), "{gone}");
        assert!(gone.contains("127.0.0.1"), "{gone}");
        let none = pick(&[], None).expect_err("no booted simulator");
        assert!(none.contains("127.0.0.1"), "{none}");
    }
}
