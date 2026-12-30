//! Reads what cargo says an artifact is made of.

use std::path::PathBuf;

pub(crate) fn parse(text: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut logical = String::new();
    for line in text.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(prefix) = line.strip_suffix('\\') {
            logical.push_str(prefix);
            continue;
        }
        logical.push_str(line);
        rule(&logical, &mut paths);
        logical.clear();
    }
    if !logical.is_empty() {
        rule(&logical, &mut paths);
    }
    paths
}

fn rule(line: &str, out: &mut Vec<PathBuf>) {
    let mut escaped = false;
    let Some(colon) = line.char_indices().find_map(|(at, ch)| {
        if escaped {
            escaped = false;
            None
        } else if ch == '\\' {
            escaped = true;
            None
        } else {
            (ch == ':').then_some(at)
        }
    }) else {
        return;
    };
    let mut path = String::new();
    let mut chars = line[colon + 1..].chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                if let Some(escaped) = chars.next() {
                    path.push(escaped);
                }
            }
            ch if ch.is_whitespace() => {
                if !path.is_empty() {
                    out.push(PathBuf::from(std::mem::take(&mut path)));
                }
            }
            ch => path.push(ch),
        }
    }
    if !path.is_empty() {
        out.push(PathBuf::from(path));
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::parse;

    #[test]
    fn continuations_and_escaped_spaces_are_one_path() {
        let text = "target/libnotes.dylib: /work/a.rs \\\n /work/foo\\ bar.rs /work/b.rs\n";
        assert_eq!(
            parse(text),
            Vec::from([
                PathBuf::from("/work/a.rs"),
                PathBuf::from("/work/foo bar.rs"),
                PathBuf::from("/work/b.rs"),
            ])
        );
    }
}
