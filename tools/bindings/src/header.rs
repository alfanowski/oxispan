//! The C header: the geometry, as `oxispan_ffi::component!` exports it.

use std::fmt::Write;

use oxispan::custom::{Function, Passed};

use crate::Bindings;
use crate::names::slashes;

pub(crate) fn write(bindings: &Bindings<'_>) -> String {
    let mut out = format!("{}#pragma once\n\n#include <stdint.h>\n", bindings.notice());
    for contract in bindings.contracts {
        let name = contract.data.name;
        let _ = write!(
            out,
            "\n/// The fingerprint of the contract that the library was built from.\n\
             uint64_t oxispan_contract_{name}(void);\n"
        );
        for place in contract.places {
            let sides: String = place
                .fields
                .iter()
                .map(|side| format!("{}    double {};\n", slashes("    ", side.doc), side.name))
                .collect();
            let doc = slashes("", place.doc);
            let place = place.name;
            let _ = write!(out, "\n{doc}typedef struct {{\n{sides}}} {name}{place};\n");
        }
        for function in contract.geometry {
            let _ = write!(
                out,
                "\n{}{}",
                slashes("", function.doc),
                declare(name, function)
            );
        }
    }
    out
}

fn declare(component: &str, function: &Function) -> String {
    let mut takes: Vec<String> = function
        .takes
        .iter()
        .map(|(name, passed)| match passed {
            Passed::Number => format!("double {name}"),
            Passed::Index => format!("uint32_t {name}"),
            Passed::Input => format!("const double *_Nonnull {name}, uint32_t {name}_count"),
            Passed::Output => format!("double *_Nonnull {name}, uint32_t {name}_count"),
        })
        .collect();
    let gives = match function.gives {
        "f64" => "double",
        "u32" => "uint32_t",
        place => {
            takes.push(format!("{component}{place} *_Nonnull place"));
            "void"
        }
    };
    let takes = if takes.is_empty() {
        "void".to_owned()
    } else {
        takes.join(", ")
    };
    format!("{gives} oxispan_{component}_{}({takes});\n", function.name)
}
