//! A number that changes when a contract does.
//!
//! C does not notice that a function has got another list of parameters: it
//! reads whatever is there. So the library exports the fingerprint of each
//! contract, the bindings hold the one they were written from, and a renderer
//! compares the two before it uses either.

use crate::custom::{Contract, Function, Passed, Record, Shape, Spoken};

impl Contract {
    /// The fingerprint of all that the three languages agree on: names, types,
    /// and their order. Comments are not in it, nor is the Kotlin source.
    #[must_use]
    pub const fn fingerprint(&self) -> u64 {
        Hash::NEW
            .record(&self.data)
            .records(self.events)
            .byte(match self.spoken {
                Spoken::Parts => 0,
                Spoken::Values => 1,
            })
            .records(self.places)
            .functions(self.geometry)
            .0
    }
}

/// FNV-1a. It guards against mistakes, not against malice.
///
/// A name ends with a byte that UTF-8 does not have and a list starts with its
/// length, so two contracts never feed it the same bytes.
#[derive(Clone, Copy)]
pub(crate) struct Hash(u64);

impl Hash {
    /// To be changed whenever numbers or values cross in another way: the
    /// contracts stay the same, and their old bindings are wrong all the same.
    pub(crate) const NEW: Self = Self(0xcbf2_9ce4_8422_2325);
    const PRIME: u64 = 0x0100_0000_01b3;

    pub(crate) const fn byte(self, byte: u8) -> Self {
        Self((self.0 ^ byte as u64).wrapping_mul(Self::PRIME))
    }

    pub(crate) const fn bytes(mut self, bytes: &[u8]) -> Self {
        let mut index = 0;
        while index < bytes.len() {
            self = self.byte(bytes[index]);
            index += 1;
        }
        self
    }

    pub(crate) const fn name(self, name: &str) -> Self {
        self.bytes(name.as_bytes()).byte(0xff)
    }

    const fn length(self, length: usize) -> Self {
        // Always eight bytes: the library may be 32 bits and the Mac is not.
        self.bytes(&(length as u64).to_le_bytes())
    }

    pub(crate) const fn finish(self) -> u64 {
        self.0
    }

    const fn records(mut self, records: &[Record]) -> Self {
        self = self.length(records.len());
        let mut index = 0;
        while index < records.len() {
            self = self.record(&records[index]);
            index += 1;
        }
        self
    }

    const fn record(mut self, record: &Record) -> Self {
        self = self.name(record.name).length(record.fields.len());
        let mut index = 0;
        while index < record.fields.len() {
            let field = &record.fields[index];
            self = self.name(field.name).shape(&field.shape);
            index += 1;
        }
        self
    }

    const fn shape(self, shape: &Shape) -> Self {
        match shape {
            Shape::Flag => self.byte(0),
            Shape::Number => self.byte(1),
            Shape::Index => self.byte(2),
            Shape::Text => self.byte(3),
            Shape::List(item) => self.byte(4).shape(item),
            Shape::Optional(item) => self.byte(5).shape(item),
            Shape::Record(record) => self.byte(6).record(record),
        }
    }

    const fn functions(mut self, functions: &[Function]) -> Self {
        self = self.length(functions.len());
        let mut index = 0;
        while index < functions.len() {
            let Function {
                name, takes, gives, ..
            } = functions[index];
            self = self.name(name).length(takes.len());
            let mut argument = 0;
            while argument < takes.len() {
                let (name, passed) = takes[argument];
                self = self.name(name).byte(match passed {
                    Passed::Number => 0,
                    Passed::Index => 1,
                    Passed::Input => 2,
                    Passed::Output => 3,
                });
                argument += 1;
            }
            self = self.name(gives);
            index += 1;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use crate::custom::{Contract, Field, Function, Passed, Record, Shape, Spoken};

    const fn field(name: &'static str, shape: Shape) -> Field {
        Field {
            name,
            doc: "",
            shape,
        }
    }

    const fn record(name: &'static str, fields: &'static [Field]) -> Record {
        Record {
            name,
            doc: "",
            fields,
        }
    }

    const fn function(
        name: &'static str,
        takes: &'static [(&'static str, Passed)],
        gives: &'static str,
    ) -> Function {
        Function {
            name,
            doc: "",
            takes,
            gives,
        }
    }

    const ENDS: &[Field] = &[field("x", Shape::Number), field("y", Shape::Number)];
    const TIP: Function = function(
        "tip",
        &[("amount", Passed::Number), ("side", Passed::Number)],
        "Tip",
    );
    const MARK: Function = function(
        "mark",
        &[("marks", Passed::Input), ("near", Passed::Number)],
        "u32",
    );
    const DIAL: Contract = Contract {
        data: record(
            "Dial",
            &[field("amount", Shape::Number), field("on", Shape::Flag)],
        ),
        events: &[
            record("Turned", &[field("to", Shape::Number)]),
            record("Reset", &[]),
        ],
        spoken: Spoken::Values,
        spoken_doc: "",
        places: &[record("Tip", ENDS)],
        geometry: &[TIP, MARK],
        kotlin: "",
    };

    const fn data(fields: &'static [Field]) -> Contract {
        Contract {
            data: record("Dial", fields),
            ..DIAL
        }
    }

    const fn events(events: &'static [Record]) -> Contract {
        Contract { events, ..DIAL }
    }

    const fn places(places: &'static [Record]) -> Contract {
        Contract { places, ..DIAL }
    }

    const fn geometry(geometry: &'static [Function]) -> Contract {
        Contract { geometry, ..DIAL }
    }

    const SEAT: Shape = Shape::Record(record("Seat", &[field("name", Shape::Text)]));
    const STOOL: Shape = Shape::Record(record("Seat", &[field("name", Shape::Index)]));

    /// The dial, and what it becomes by one change at a time.
    const CONTRACTS: &[Contract] = &[
        DIAL,
        // Names.
        Contract {
            data: record("Knob", DIAL.data.fields),
            ..DIAL
        },
        data(&[field("angle", Shape::Number), field("on", Shape::Flag)]),
        events(&[
            record("Moved", &[field("to", Shape::Number)]),
            record("Reset", &[]),
        ]),
        places(&[record("End", ENDS)]),
        geometry(&[function("end", TIP.takes, "Tip"), MARK]),
        // Types.
        data(&[field("amount", Shape::Index), field("on", Shape::Flag)]),
        data(&[
            field("amount", Shape::List(&Shape::Number)),
            field("on", Shape::Flag),
        ]),
        data(&[
            field("amount", Shape::Optional(&Shape::Number)),
            field("on", Shape::Flag),
        ]),
        data(&[field("amount", SEAT), field("on", Shape::Flag)]),
        data(&[field("amount", STOOL), field("on", Shape::Flag)]),
        events(&[
            record("Turned", &[field("to", Shape::Index)]),
            record("Reset", &[]),
        ]),
        geometry(&[function("tip", TIP.takes, "f64"), MARK]),
        geometry(&[
            TIP,
            function(
                "mark",
                &[("marks", Passed::Output), ("near", Passed::Number)],
                "u32",
            ),
        ]),
        // Order.
        data(&[field("on", Shape::Flag), field("amount", Shape::Number)]),
        events(&[
            record("Reset", &[]),
            record("Turned", &[field("to", Shape::Number)]),
        ]),
        places(&[record(
            "Tip",
            &[field("y", Shape::Number), field("x", Shape::Number)],
        )]),
        geometry(&[MARK, TIP]),
        geometry(&[
            function(
                "tip",
                &[("side", Passed::Number), ("amount", Passed::Number)],
                "Tip",
            ),
            MARK,
        ]),
        // How many there are, and how it is read aloud.
        data(&[field("amount", Shape::Number)]),
        events(&[]),
        places(&[]),
        geometry(&[]),
        Contract {
            spoken: Spoken::Parts,
            ..DIAL
        },
    ];

    #[test]
    fn whatever_the_languages_agree_on_changes_it() {
        let fingerprints: HashSet<_> = CONTRACTS.iter().map(Contract::fingerprint).collect();
        assert_eq!(fingerprints.len(), CONTRACTS.len());
    }

    #[test]
    fn a_comment_does_not_change_it() {
        const COMMENTED: Contract = Contract {
            data: Record {
                doc: "A dial.",
                fields: &[
                    Field {
                        doc: "Where it is.",
                        ..field("amount", Shape::Number)
                    },
                    field("on", Shape::Flag),
                ],
                ..DIAL.data
            },
            spoken_doc: "The amount.",
            geometry: &[
                Function {
                    doc: "Where it ends.",
                    ..TIP
                },
                MARK,
            ],
            kotlin: "package com.example",
            ..DIAL
        };
        assert_eq!(COMMENTED.fingerprint(), DIAL.fingerprint());
    }
}
