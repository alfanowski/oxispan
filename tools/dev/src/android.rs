//! Joins the tool to a debug app on a connected Android phone or emulator.

use std::env;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};

/// The start intent extra carrying `<port>:<64 lowercase hex digits>`.
pub(crate) const EXTRA: &str = "dev.ferrux.dev";

/// Runs `app` as the tool, starts `package` on the chosen device once the tool listens,
/// and keeps forwarding the tool's terminal.
///
/// # Errors
///
/// When the tool does not start or listen, when no single Android device can be chosen,
/// or when `adb` cannot make the reverse port or start the app.
pub(crate) fn run(app: &str, package: &str) -> Result<(), String> {
    let exe = env::current_exe().map_err(|error| format!("cannot find the tool: {error}"))?;
    let mut child = Command::new(exe)
        .arg(app)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start the tool: {error}"))?;
    let result = watch(&mut child, package);
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn watch(child: &mut Child, package: &str) -> Result<(), String> {
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "the tool did not leave its output to read".to_owned())?;
    let mut reader = BufReader::new(stderr);
    let mut line = String::new();
    let mut started = false;
    loop {
        line.clear();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| format!("cannot read the tool's output: {error}"))?;
        if read == 0 {
            break;
        }
        let _ = io::stderr().write_all(line.as_bytes());
        if !started && let Some((port, secret)) = listening(&line) {
            start_app(package, port, &secret)?;
            started = true;
        }
    }
    let status = child
        .wait()
        .map_err(|error| format!("the tool did not finish: {error}"))?;
    if !started {
        return Err("the tool stopped before it started listening".to_owned());
    }
    if status.success() {
        Ok(())
    } else {
        Err(format!("the tool stopped with {status}"))
    }
}

fn listening(line: &str) -> Option<(u16, String)> {
    let rest = line.split("ferrux dev: listening on 127.0.0.1:").nth(1)?;
    let (port, secret) = rest.split_once(" secret ")?;
    Some((port.trim().parse().ok()?, secret.trim().to_owned()))
}

/// The extra's value: the port and the secret, in the one form the app reads.
pub(crate) fn extra(port: u16, secret: &str) -> String {
    format!("{port}:{secret}")
}

/// Runs one adb command against `serial`, and returns its output.
fn adb(serial: &str, words: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("adb")
        .arg("-s")
        .arg(serial)
        .args(words)
        .output()
        .map_err(|error| format!("cannot run adb: {error}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let said = if said.is_empty() {
            format!("adb {} failed", words.join(" "))
        } else {
            format!("adb {} failed: {said}", words.join(" "))
        };
        return Err(said);
    }
    Ok(output.stdout)
}

/// The one connected device, or the name in `ANDROID_SERIAL`.
pub(crate) fn choose_device() -> Result<String, String> {
    let output = Command::new("adb")
        .arg("devices")
        .output()
        .map_err(|error| format!("cannot run adb: {error}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(format!("adb devices failed: {said}"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let serials: Vec<String> = text
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let serial = fields.next()?;
            (fields.next() == Some("device")).then(|| serial.to_owned())
        })
        .collect();
    let chosen = env::var("ANDROID_SERIAL")
        .ok()
        .filter(|name| !name.is_empty());
    pick(&serials, chosen.as_deref())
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

fn start_app(package: &str, port: u16, secret: &str) -> Result<(), String> {
    let serial = choose_device()?;
    let reverse = format!("tcp:{port}");
    adb(&serial, &["reverse", &reverse, &reverse])?;
    adb(&serial, &["shell", "am", "force-stop", package])?;
    let component = format!("{package}/.MainActivity");
    let value = extra(port, secret);
    adb(
        &serial,
        &[
            "shell",
            "am",
            "start",
            "-W",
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
    use super::{extra, listening, pick};

    #[test]
    fn the_listening_line_gives_the_port_and_secret() {
        let line = "ferrux dev: listening on 127.0.0.1:54321 secret 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n";
        let (port, secret) = listening(line).expect("a listening line");
        assert_eq!(port, 54321);
        assert_eq!(secret.len(), 64);
        assert_eq!(
            extra(port, &secret),
            "54321:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        );
        assert!(listening("ferrux dev: built in 120 ms").is_none());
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
