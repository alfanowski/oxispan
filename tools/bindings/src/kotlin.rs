//! The Kotlin side. It is always in `dev.ferrux.custom`, because the names of
//! JNI functions contain the package.

use std::fmt::Write;

use ferrux::custom::{Contract, Function, Passed, Record, Shape, Spoken};

use crate::names::{camel, lines};
use crate::{Bindings, Owner};

pub(crate) fn write(bindings: &Bindings<'_>) -> String {
    let mut functions = bindings.contracts.iter().flat_map(|it| it.geometry);
    let mut imports = Vec::new();
    if functions.any(crosses_buffers) {
        imports.push("import java.nio.DoubleBuffer\n".to_owned());
    }
    let mut drawings = String::new();
    if let Owner::App { libraries } = bindings.owner {
        let of_libraries = libraries.iter().map(|(_, contract)| contract);
        for contract in of_libraries.chain(bindings.contracts) {
            imports.extend(import(contract));
            let _ = writeln!(drawings, "        {}View,", contract.data.name);
        }
        drawings = format!(
            "\n/** Everything that draws a component of this app. */\n\
             object Drawings {{\n    \
             val all: List<Drawing<*, *>> = listOf(\n{drawings}    )\n}}\n"
        );
    }
    imports.sort_unstable();
    if !imports.is_empty() {
        imports.insert(0, "\n".to_owned());
    }
    let imports = imports.concat();
    let mut out = format!(
        "{}package dev.ferrux.custom\n{imports}{drawings}",
        bindings.notice()
    );
    for contract in bindings.contracts {
        component(&mut out, contract, bindings.command);
    }
    for found in bindings.records() {
        record(&mut out, &found, &format!("Shape<{}>", found.name), "");
    }
    out
}

/// Whether a function takes a buffer, or needs one to give back a place.
fn crosses_buffers(function: &Function) -> bool {
    let buffer = |(_, passed): &(_, _)| matches!(passed, Passed::Input | Passed::Output);
    function.takes.iter().any(buffer) || !matches!(function.gives, "f64" | "u32")
}

/// The import of a drawing, unless it is in the package of the bindings.
///
/// # Panics
///
/// When its source has no package: nothing could name it.
fn import(contract: &Contract) -> Option<String> {
    let name = contract.data.name;
    let package = contract
        .kotlin
        .lines()
        .find_map(|line| line.strip_prefix("package "))
        .unwrap_or_else(|| panic!("the Kotlin source that draws {name} names no package"))
        .trim();
    (package != "dev.ferrux.custom").then(|| format!("import {package}.{name}View\n"))
}

/// A doc comment that opens and closes, as in Kotlin.
fn stars(indent: &str, doc: &str) -> String {
    let doc = doc.replace("*/", "* /");
    let lines: Vec<&str> = lines(&doc).collect();
    match lines[..] {
        [] => String::new(),
        [line] => format!("{indent}/** {line} */\n"),
        _ => {
            let lines: String = lines
                .iter()
                .map(|line| format!("{}\n", format!("{indent} * {line}").trim_end()))
                .collect();
            format!("{indent}/**\n{lines}{indent} */\n")
        }
    }
}

fn component(out: &mut String, contract: &Contract, command: &str) {
    let name = contract.data.name;
    let spoken = match contract.spoken {
        Spoken::Parts => "Parts",
        Spoken::Values => "Values",
    };
    let more = format!(
        "        override val name = \"{name}\"\n        \
         override val spoken = Spoken.{spoken}\n        \
         override val origin get() =\n            \
         Origin({:#018x}uL.toLong(), {name}Contract::fingerprint, {command:?})\n",
        contract.fingerprint()
    );
    record(out, &contract.data, &format!("Component<{name}>"), &more);
    let _ = write!(
        out,
        "\ninternal object {name}Contract {{\n    \
         /** The fingerprint of the contract that the library was built from. */\n    \
         external fun fingerprint(): Long\n}}\n"
    );
    events(out, name, contract.events);
    let doc = format!(
        "Draws a `{name}`. What `part` has to say:\n\n{}",
        contract.spoken_doc
    );
    let _ = write!(
        out,
        "\n{}interface {name}Drawing : Drawing<{name}, {name}Event> {{\n    \
         override val component get() = {name}\n}}\n",
        stars("", &doc)
    );
    for place in contract.places {
        self::place(out, name, place);
    }
    if !contract.geometry.is_empty() {
        let functions: Vec<String> = contract
            .geometry
            .iter()
            .map(|function| geometry(name, function))
            .collect();
        let _ = write!(
            out,
            "\n/** The mathematics of `{name}`, in Rust. Any of it can be asked for on every frame. */\n\
             object {name}Geometry {{\n{}}}\n",
            functions.join("\n")
        );
    }
}

fn kind(shape: &Shape) -> String {
    match shape {
        Shape::Flag => "Boolean".into(),
        Shape::Number => "Double".into(),
        Shape::Index => "Int".into(),
        Shape::Text => "String".into(),
        Shape::List(Shape::Number) => "Numbers".into(),
        Shape::List(item) => format!("List<{}>", kind(item)),
        Shape::Optional(item) => format!("{}?", kind(item)),
        Shape::Record(record) => record.name.into(),
    }
}

/// What reads and writes a value of this shape.
fn reader(shape: &Shape) -> String {
    match shape {
        Shape::Flag => "FlagShape".into(),
        Shape::Number => "NumberShape".into(),
        Shape::Index => "IndexShape".into(),
        Shape::Text => "TextShape".into(),
        Shape::List(Shape::Number) => "NumbersShape".into(),
        Shape::List(item) => format!("ListShape({})", reader(item)),
        Shape::Optional(item) => format!("OptionalShape({})", reader(item)),
        Shape::Record(record) => record.name.into(),
    }
}

fn record(out: &mut String, record: &Record, companion: &str, more: &str) {
    let (mut declared, mut read, mut written) = (String::new(), String::new(), String::new());
    for (index, field) in record.fields.iter().enumerate() {
        let (name, reader) = (camel(field.name), reader(&field.shape));
        let _ = writeln!(
            declared,
            "{}    val {name}: {},",
            stars("    ", field.doc),
            kind(&field.shape)
        );
        let _ = writeln!(
            read,
            "                {name} = {reader}.read(fields[{index}]),"
        );
        let _ = writeln!(written, "            {reader}.write(shown.{name}),");
    }
    let _ = write!(
        out,
        "\n{}data class {name}(\n{declared}) {{\n    \
         companion object : {companion} {{\n{more}{}        \
         override fun read(value: WireValue): {name} {{\n            \
         val fields = value.fields({count})\n            \
         return {name}(\n{read}            )\n        }}\n\n        \
         override fun write(shown: {name}): WireValue = WireValue.Many(listOf(\n{written}        ))\n    }}\n}}\n",
        stars("", record.doc),
        if more.is_empty() { "" } else { "\n" },
        name = record.name,
        count = record.fields.len(),
    );
}

fn events(out: &mut String, component: &str, events: &[Record]) {
    let cases: Vec<String> = events
        .iter()
        .enumerate()
        .map(|(index, event)| {
            let fields = event.fields.iter();
            let carried: Vec<String> = fields
                .clone()
                .map(|field| format!("val {}: {}", camel(field.name), kind(&field.shape)))
                .collect();
            let values: Vec<String> = fields
                .map(|field| format!("{}.write({})", reader(&field.shape), camel(field.name)))
                .collect();
            let declared = if carried.is_empty() {
                format!("data object {}", event.name)
            } else {
                format!("data class {}({})", event.name, carried.join(", "))
            };
            format!(
                "{}    {declared} : {component}Event {{\n        \
                 override val event get() = {index}\n        \
                 override val values get() = listOf<WireValue>({})\n    }}\n",
                stars("    ", event.doc),
                values.join(", ")
            )
        })
        .collect();
    let _ = write!(
        out,
        "\n/** What a `{component}` reports. */\n\
         sealed interface {component}Event : Report {{\n{}}}\n",
        cases.join("\n")
    );
}

fn place(out: &mut String, component: &str, place: &Record) {
    let sides: String = place
        .fields
        .iter()
        .enumerate()
        .map(|(index, side)| {
            let (doc, name) = (stars("    ", side.doc), camel(side.name));
            format!("{doc}    val {name} get() = numbers[{index}]\n")
        })
        .collect();
    let doc = format!(
        "{}\nIt belongs to whoever asks, who reuses it: no frame has to allocate one.",
        place.doc
    );
    let _ = write!(
        out,
        "\n{}class {component}{} {{\n    \
         internal val numbers = Numbers({})\n\n{sides}}}\n",
        stars("", &doc),
        place.name,
        place.fields.len()
    );
}

fn geometry(component: &str, function: &Function) -> String {
    let (mut takes, mut hands, mut crosses) = (Vec::new(), Vec::new(), Vec::new());
    let (mut buffers, mut outputs) = (Vec::new(), Vec::new());
    for (name, passed) in function.takes {
        let name = camel(name);
        let plain = match passed {
            Passed::Number => "Double",
            Passed::Index => "Int",
            Passed::Input | Passed::Output => {
                if *passed == Passed::Output {
                    outputs.push(name.clone());
                }
                takes.push(format!("{name}: Numbers"));
                hands.push(format!("{name}.buffer, {name}.size"));
                crosses.push(format!("{name}: DoubleBuffer, {name}Count: Int"));
                buffers.push(name);
                continue;
            }
        };
        takes.push(format!("{name}: {plain}"));
        crosses.push(format!("{name}: {plain}"));
        hands.push(name);
    }
    let (name, doc) = (camel(function.name), stars("    ", function.doc));
    let gives = match function.gives {
        "f64" => ": Double",
        "u32" => ": Int",
        place => {
            let place = format!("{component}{place}");
            takes.push(format!("into: {place}"));
            hands.push("into.numbers.buffer".into());
            crosses.push("into: DoubleBuffer".into());
            let (takes, crosses) = (takes.join(", "), crosses.join(", "));
            return format!(
                "{doc}    fun {name}({takes}): {place} {{\n{}        \
                 {name}({})\n        return into\n    }}\n\n    \
                 private external fun {name}({crosses})\n",
                apart(&outputs, &buffers),
                hands.join(", ")
            );
        }
    };
    let (takes, crosses) = (takes.join(", "), crosses.join(", "));
    if buffers.is_empty() {
        return format!("{doc}    external fun {name}({takes}){gives}\n");
    }
    format!(
        "{doc}    fun {name}({takes}){gives} {{\n{}        \
         return {name}({})\n    }}\n\n    \
         private external fun {name}({crosses}){gives}\n",
        apart(&outputs, &buffers),
        hands.join(", ")
    )
}

/// Rust writes only where nobody else reads. Swift checks that by itself.
fn apart(outputs: &[String], buffers: &[String]) -> String {
    let mut checks = String::new();
    for (index, output) in outputs.iter().enumerate() {
        let others = buffers
            .iter()
            .filter(|buffer| *buffer != output && !outputs[..index].contains(buffer));
        for other in others {
            let _ = writeln!(
                checks,
                "        require({output} !== {other}) {{ \"{output} and {other} are the same numbers\" }}"
            );
        }
    }
    checks
}
