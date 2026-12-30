//! Notices when a file cargo named has changed, by looking every so often.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

/// How long between looks at the files.
pub(crate) const PERIOD: std::time::Duration = std::time::Duration::from_millis(50);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    length: u64,
}

fn stamp(path: &PathBuf) -> Option<Stamp> {
    let metadata = fs::metadata(path).ok()?;
    Some(Stamp {
        modified: metadata.modified().ok(),
        length: metadata.len(),
    })
}

/// The files of the app as cargo last described them.
pub(crate) struct Watch {
    files: BTreeMap<PathBuf, Option<Stamp>>,
}

impl Watch {
    /// Watches `paths` from their state now.
    pub(crate) fn new(paths: Vec<PathBuf>) -> Self {
        let mut files = BTreeMap::new();
        for path in paths {
            files.entry(path).or_insert_with_key(stamp);
        }
        Self { files }
    }

    /// Looks at every file; true when any changed since the last look.
    pub(crate) fn changed(&mut self) -> bool {
        let mut changed = false;
        for (path, old) in &mut self.files {
            let now = stamp(path);
            if *old != now {
                *old = now;
                changed = true;
            }
        }
        changed
    }

    /// Replaces the set with a new dep-info, keeping their current state.
    /// True when a file new in this build was saved since `started`.
    pub(crate) fn replace(&mut self, paths: Vec<PathBuf>, started: SystemTime) -> bool {
        let old = std::mem::take(&mut self.files);
        let mut late = false;
        for path in paths {
            if self.files.contains_key(&path) {
                continue;
            }
            let state = if let Some(state) = old.get(&path) {
                *state
            } else {
                let state = stamp(&path);
                if state
                    .and_then(|state| state.modified)
                    .is_some_and(|modified| modified >= started)
                {
                    late = true;
                }
                state
            };
            self.files.insert(path, state);
        }
        late
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    use super::Watch;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ferrux-dev-watch-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch directory");
        dir.join("file.rs")
    }

    #[test]
    fn a_new_file_saved_since_the_build_started_counts_as_changed() {
        let path = scratch("new");
        let started = SystemTime::now();
        let mut watch = Watch::new(Vec::new());
        let later = started + Duration::from_millis(10);
        fs::write(&path, "one").expect("writes");
        let file = fs::File::options().write(true).open(&path).expect("opens");
        file.set_modified(later).expect("sets a later time");
        assert!(watch.replace(vec![path.clone()], started));
        assert!(!watch.replace(vec![path.clone()], started));
        assert!(!watch.changed());
        fs::remove_dir_all(path.parent().expect("a parent")).expect("cleans up");
    }

    #[test]
    fn a_save_changes_the_stamp_once() {
        let path = scratch("once");
        fs::write(&path, "one").expect("writes");
        let mut watch = Watch::new(vec![path.clone()]);
        assert!(!watch.changed());
        // Some filesystems give a write and a rewrite the same tick.
        std::thread::sleep(Duration::from_millis(20));
        let later = SystemTime::now() + Duration::from_secs(1);
        fs::write(&path, "two").expect("writes");
        let file = fs::File::options().write(true).open(&path).expect("opens");
        file.set_modified(later).expect("sets a later time");
        assert!(watch.changed());
        assert!(!watch.changed());
        fs::remove_dir_all(path.parent().expect("a parent")).expect("cleans up");
    }
}
