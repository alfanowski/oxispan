//! The Swift side.

use std::fmt::Write;

use ferrux::custom::{Contract, Field, Function, Passed, Record, Shape, Spoken};

use crate::names::{camel, slashes};
use crate::{Bindings, Owner};

pub(crate) fn write(bindings: &Bindings<'_>) -> String {
    let mut modules = vec!["Ferrux"];
    match bindings.owner {
        Owner::App { libraries } => modules.extend(libraries.iter().map(|(module, _)| *module)),
        Owner::Library { module } => modules.push(module),
    }
    modules.sort_unstable();
    modules.dedup();

    let mut out = bindings.notice();
    for module in modules {
        let _ = writeln!(out, "import {module}");
    }
    for contract in bindings.contracts {
        component(&mut out, contract, bindings.command);
    }
    for found in bindings.records() {
        record(&mut out, &found, "Datum");
    }
    if let Owner::App { libraries } = bindings.owner {
        let own = bindings.contracts.iter();
        let drawings: String = libraries
            .iter()
            .map(|(_, contract)| contract)
            .chain(own)
            .map(|contract| format!("        {}View.self,\n", contract.data.name))
            .collect();
        let _ = write!(
            out,
            "\n/// Everything that draws a component of this app: what `FerruxApp.drawings` returns.\n\
             enum Drawings {{\n    \
             @MainActor static let all: [any Drawing.Type] = [\n{drawings}    ]\n}}\n"
        );
    }
    out
}

fn component(out: &mut String, contract: &Contract, command: &str) {
    let name = contract.data.name;
    record(out, &contract.data, "Component");
    let spoken = match contract.spoken {
        Spoken::Parts => "parts",
        Spoken::Values => "values",
    };
    let _ = write!(
        out,
        "\nextension {name} {{\n    \
         public typealias Event = {name}Event\n    \
         public static let name = \"{name}\"\n    \
         public static let spoken = Spoken.{spoken}\n    \
         public static var origin: Origin {{\n        \
         Origin(bindings: {:#018x}, library: ferrux_contract_{name}(), command: {command:?})\n    \
         }}\n}}\n",
        contract.fingerprint()
    );
    events(out, name, contract.events);
    let doc = slashes("", contract.spoken_doc);
    let _ = write!(
        out,
        "\n/// Draws a `{name}`. What `part(at:)` has to say:\n///\n{doc}\
         public protocol {name}Drawing: Drawing where Shown == {name} {{}}\n"
    );
    if !contract.geometry.is_empty() {
        let functions: Vec<String> = contract
            .geometry
            .iter()
            .map(|function| geometry(name, function))
            .collect();
        let _ = write!(
            out,
            "\n/// The mathematics of `{name}`, in Rust. Any of it can be asked for on every frame.\n\
             enum {name}Geometry {{\n{}}}\n",
            functions.join("\n")
        );
    }
}

fn shape(shape: &Shape) -> String {
    match shape {
        Shape::Flag => "Bool".into(),
        Shape::Number => "Double".into(),
        Shape::Index => "Int".into(),
        Shape::Text => "String".into(),
        Shape::List(item) => format!("[{}]", self::shape(item)),
        Shape::Optional(item) => format!("Optional<{}>", self::shape(item)),
        Shape::Record(record) => record.name.into(),
    }
}

fn record(out: &mut String, record: &Record, conforms: &str) {
    let (name, count) = (record.name, record.fields.len());
    let each = |write: &dyn Fn(usize, &str, &Field) -> String| -> String {
        let fields = record.fields.iter().enumerate();
        fields
            .map(|(index, field)| write(index, &camel(field.name), field))
            .collect()
    };
    let declared = each(&|_, name, field| {
        let doc = slashes("    ", field.doc);
        format!("{doc}    public var {name}: {}\n", shape(&field.shape))
    });
    let read = each(&|index, name, field| {
        let shape = shape(&field.shape);
        format!(",\n              let {name} = {shape}.read(fields[{index}])")
    });
    let handed: Vec<String> = record
        .fields
        .iter()
        .map(|field| camel(field.name))
        .map(|name| format!("{name}: {name}"))
        .collect();
    let written: Vec<String> = record
        .fields
        .iter()
        .map(|field| format!("{}.value", camel(field.name)))
        .collect();
    let _ = write!(
        out,
        "\n{doc}public struct {name}: {conforms} {{\n{declared}}}\n\n\
         extension {name} {{\n    \
         public static func read(_ value: WireValue) -> Self? {{\n        \
         guard let fields = value.fields({count}){read}\n        \
         else {{ return nil }}\n        \
         return Self({})\n    }}\n\n    \
         public var value: WireValue {{ .list([{}]) }}\n}}\n",
        handed.join(", "),
        written.join(", "),
        doc = slashes("", record.doc),
    );
}

fn events(out: &mut String, component: &str, events: &[Record]) {
    let (mut cases, mut reports) = (String::new(), String::new());
    for (index, event) in events.iter().enumerate() {
        let name = camel(event.name);
        let fields: Vec<_> = event
            .fields
            .iter()
            .map(|field| (camel(field.name), shape(&field.shape)))
            .collect();
        let list = |write: &dyn Fn(&str, &str) -> String| -> String {
            let written: Vec<_> = fields
                .iter()
                .map(|(name, shape)| write(name, shape))
                .collect();
            written.join(", ")
        };
        let (mut carried, mut bound) = (String::new(), String::new());
        if !fields.is_empty() {
            carried = format!("({})", list(&|name, shape| format!("{name}: {shape}")));
            bound = format!("({})", list(&|name, _| format!("let {name}")));
        }
        let values = list(&|name, _| format!("{name}.value"));
        let _ = writeln!(
            cases,
            "{}    case {name}{carried}",
            slashes("    ", event.doc)
        );
        let _ = writeln!(
            reports,
            "        case .{name}{bound}: ({index}, [{values}])"
        );
    }
    let _ = write!(
        out,
        "\n/// What a `{component}` reports.\n\
         public enum {component}Event: Report {{\n{cases}\n    \
         public var report: (event: UInt8, values: [WireValue]) {{\n        \
         switch self {{\n{reports}        }}\n    }}\n}}\n"
    );
}

fn geometry(component: &str, function: &Function) -> String {
    let (mut takes, mut hands) = (Vec::new(), Vec::new());
    for (name, passed) in function.takes {
        let name = camel(name);
        let (take, hand) = match passed {
            Passed::Number => ("Double", name.clone()),
            Passed::Index => ("Int", format!("UInt32({name})")),
            Passed::Input => ("[Double]", format!("{name}, UInt32({name}.count)")),
            Passed::Output => ("inout [Double]", format!("&{name}, UInt32({name}.count)")),
        };
        takes.push(format!("{name}: {take}"));
        hands.push(hand);
    }
    let call = format!("ferrux_{component}_{}", function.name);
    let (gives, body) = match function.gives {
        "f64" => ("Double".into(), format!("{call}({})", hands.join(", "))),
        "u32" => ("Int".into(), format!("Int({call}({}))", hands.join(", "))),
        place => {
            let place = format!("{component}{place}");
            hands.push("&place".into());
            let hands = hands.join(", ");
            let body =
                format!("var place = {place}()\n        {call}({hands})\n        return place");
            (place, body)
        }
    };
    format!(
        "{}    static func {}({}) -> {gives} {{\n        {body}\n    }}\n",
        slashes("    ", function.doc),
        camel(function.name),
        takes.join(", "),
    )
}
