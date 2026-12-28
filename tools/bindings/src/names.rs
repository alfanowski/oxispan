//! Names and comments, from Rust's customs to the others'.

/// Words that Swift or Kotlin keep for themselves and Rust does not. Both
/// accept them between backticks.
const RESERVED: [&str; 38] = [
    "associatedtype",
    "case",
    "catch",
    "class",
    "default",
    "defer",
    "deinit",
    "do",
    "extension",
    "fallthrough",
    "fileprivate",
    "fun",
    "func",
    "guard",
    "import",
    "init",
    "inout",
    "interface",
    "internal",
    "is",
    "nil",
    "null",
    "object",
    "operator",
    "package",
    "private",
    "protocol",
    "public",
    "repeat",
    "rethrows",
    "subscript",
    "switch",
    "this",
    "throw",
    "throws",
    "val",
    "var",
    "when",
];

/// `first_seat` as `firstSeat`, and `Chosen` as `chosen`.
pub(crate) fn camel(name: &str) -> String {
    let mut camel = String::with_capacity(name.len());
    let mut starts = false;
    for letter in name.chars() {
        if letter == '_' {
            starts = true;
        } else if starts {
            camel.extend(letter.to_uppercase());
            starts = false;
        } else if camel.is_empty() {
            camel.extend(letter.to_lowercase());
        } else {
            camel.push(letter);
        }
    }
    if RESERVED.contains(&camel.as_str()) {
        camel = format!("`{camel}`");
    }
    camel
}

/// The lines of a doc comment, without the space that Rust leaves in front.
pub(crate) fn lines(doc: &str) -> impl Iterator<Item = &str> {
    doc.lines()
        .map(|line| line.strip_prefix(' ').unwrap_or(line).trim_end())
}

/// A doc comment with a slash in front of each line, as in C and Swift.
pub(crate) fn slashes(indent: &str, doc: &str) -> String {
    lines(doc)
        .map(|line| format!("{}\n", format!("{indent}/// {line}").trim_end()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{camel, slashes};

    #[test]
    fn names_follow_the_customs_of_the_others() {
        assert_eq!(camel("first_seat"), "firstSeat");
        assert_eq!(camel("Chosen"), "chosen");
        assert_eq!(camel("Default"), "`default`");
    }

    #[test]
    fn a_comment_keeps_its_lines() {
        assert_eq!(
            slashes("  ", " One.\n\n Two.\n"),
            "  /// One.\n  ///\n  /// Two.\n"
        );
    }
}
