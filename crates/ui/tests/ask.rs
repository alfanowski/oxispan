//! Asking the system: the request on the wire, the answer back, and the files
//! a screen leaves behind.

mod device;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use device::Device;
use oxispan::{
    Contact, Coordinate, Credential, Date, DateTime, File, Outcome, PageAction, Place, Refusal,
    Request, Signal, Symbol, Time, add_event, add_pass, ask, browse, compose_mail, compose_message,
    confirm, current_location, define, edit_video, look_around, page, pick_contact, pick_file,
    pick_media, preview, scan, share, show_contact, show_place, sign_in, stack, take_photo,
};
use oxispan_protocol::{Answer, Event, Kind, Prop, PropKey};

fn scratch(name: &str, content: &str) -> File {
    let directory = std::env::temp_dir().join(format!("oxispan-ask-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a scratch directory");
    let path: PathBuf = directory.join(name);
    std::fs::write(&path, content).expect("a scratch file");
    File {
        path: path.to_string_lossy().into_owned(),
        content_type: "text/plain".into(),
        name: name.into(),
    }
}

fn clean_up(file: &File) {
    let _ = std::fs::remove_file(&file.path);
    if let Some(directory) = std::path::Path::new(&file.path).parent() {
        let _ = std::fs::remove_dir(directory);
    }
}

fn file(name: &str) -> File {
    File {
        path: format!("/tmp/oxispan/{name}"),
        content_type: "text/plain".into(),
        name: name.into(),
    }
}

fn contact() -> Contact {
    Contact {
        identifier: "c1".into(),
        name: "Ada".into(),
        phone_numbers: vec!["+1 555 0100".into()],
        addresses: vec!["1 Main Street".into()],
    }
}

fn place() -> Place {
    Place {
        name: "Harbour".into(),
        coordinate: Coordinate::new(45.0, 9.0).expect("a point on the earth"),
    }
}

fn credential() -> Credential {
    Credential {
        identifier: "user".into(),
        name: Some("Ada".into()),
        email: None,
        token: Some("token".into()),
        code: Some("code".into()),
    }
}

fn at(day: u8, hour: u8) -> DateTime {
    DateTime::new(
        Date::new(2026, 12, day).expect("a day"),
        Time::new(hour, 0).expect("a time"),
    )
}

fn ask_node(device: &Device, action: oxispan_protocol::NodeId) -> oxispan_protocol::NodeId {
    device
        .screen
        .view(action)
        .expect("the action is in the tree")
        .children()
        .iter()
        .copied()
        .find(|id| device.screen.view(*id).expect("a child").kind() == Kind::Ask)
        .expect("the action has an ask child")
}

fn request_tag(action: impl PageAction + 'static) -> u8 {
    let device = Device::page(page("P").action(action));
    let page_node = device.find(Kind::Page, "P");
    let action = device
        .screen
        .view(page_node)
        .expect("the page is in the tree")
        .children()
        .iter()
        .copied()
        .find(|id| device.screen.view(*id).expect("a page child").kind() == Kind::Action)
        .expect("the page has an action");
    let ask = ask_node(&device, action);
    match device.prop(ask, PropKey::Request) {
        Some(Prop::Request(request)) => request.tag(),
        other => panic!("the ask carries a request, not {other:?}"),
    }
}

#[test]
fn every_system_request_has_its_tag() {
    let file = file("file.txt");
    let contact = contact();
    let place = place();
    assert_eq!(
        request_tag(ask(
            "t",
            share("hi").address("https://e").files([file.clone()]),
            |_| {}
        )),
        0
    );
    assert_eq!(request_tag(ask("t", browse("https://e"), |_| {})), 1);
    assert_eq!(request_tag(ask("t", pick_media(5), |_| {})), 2);
    assert_eq!(request_tag(ask("t", take_photo(), |_| {})), 3);
    assert_eq!(request_tag(ask("t", pick_file(true), |_| {})), 4);
    assert_eq!(request_tag(ask("t", scan(), |_| {})), 5);
    assert_eq!(
        request_tag(ask(
            "t",
            compose_mail().to("a@b.c").subject("s").body("b"),
            |_| {}
        )),
        6
    );
    assert_eq!(
        request_tag(ask("t", compose_message().to("+1").body("b"), |_| {})),
        7
    );
    assert_eq!(request_tag(ask("t", pick_contact(), |_| {})), 8);
    assert_eq!(request_tag(ask("t", show_contact(contact), |_| {})), 9);
    assert_eq!(
        request_tag(ask(
            "t",
            add_event("Dinner", at(24, 19), at(24, 21)).notes("Bring bread"),
            |_| {}
        )),
        10
    );
    assert_eq!(request_tag(ask("t", preview(file.clone(), []), |_| {})), 11);
    assert_eq!(request_tag(ask("t", sign_in("nonce"), |_| {})), 12);
    assert_eq!(request_tag(ask("t", add_pass(file.clone()), |_| {})), 13);
    assert_eq!(
        request_tag(ask("t", define("word"), |_| {}).nowhere_else()),
        14
    );
    assert_eq!(
        request_tag(ask("t", current_location(), |_| {}).nowhere_else()),
        15
    );
    assert_eq!(
        request_tag(ask("t", edit_video(file), |_| {}).nowhere_else()),
        16
    );
    assert_eq!(
        request_tag(ask("t", show_place(place.clone()), |_| {}).nowhere_else()),
        17
    );
    assert_eq!(
        request_tag(ask("t", look_around(place), |_| {}).nowhere_else()),
        18
    );
}

#[test]
fn an_ask_keeps_everything_an_action_has() {
    let enabled = Signal::new(true);
    let seen = Rc::new(RefCell::new(Vec::<Outcome<Vec<File>>>::new()));
    let answered = {
        let seen = Rc::clone(&seen);
        move |outcome| seen.borrow_mut().push(outcome)
    };
    let mut device = Device::page(
        page("Photos").action(
            ask("Add a photo", pick_media(5), answered)
                .symbol(Symbol::Add)
                .role(oxispan::Role::Primary)
                .enabled(enabled.clone())
                .confirm(confirm("Add photos?").detail("They go in this note.")),
        ),
    );
    let action = device.find(Kind::Action, "Add a photo");
    assert_eq!(
        device.prop(action, PropKey::Symbol),
        Some(&Prop::Symbol(Symbol::Add))
    );
    assert_eq!(
        device.prop(action, PropKey::Role),
        Some(&Prop::Role(oxispan::Role::Primary))
    );
    assert_eq!(
        device.prop(action, PropKey::Enabled),
        Some(&Prop::Enabled(true))
    );
    device.find(Kind::Confirm, "Add photos?");
    let ask = ask_node(&device, action);
    assert_eq!(
        device.prop(ask, PropKey::Request),
        Some(&Prop::Request(oxispan_protocol::Request::PickMedia {
            limit: 5
        }))
    );

    enabled.set(false);
    device.turn();
    assert_eq!(
        device.prop(action, PropKey::Enabled),
        Some(&Prop::Enabled(false))
    );

    device.send(&Event::Answered {
        id: ask,
        answer: Answer::Cancelled,
    });
    assert_eq!(seen.borrow().as_slice(), [Outcome::Cancelled]);
}

#[test]
fn sign_in_carries_its_nonce_and_returns_the_code() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(page("P").action(ask("Sign in", sign_in("challenge"), {
        let seen = Rc::clone(&seen);
        move |outcome| seen.borrow_mut().push(outcome)
    })));
    let action = device.find(Kind::Action, "Sign in");
    let ask = ask_node(&device, action);
    assert_eq!(
        device.prop(ask, PropKey::Request),
        Some(&Prop::Request(oxispan_protocol::Request::SignIn {
            nonce: "challenge".into()
        }))
    );
    let credential = credential();
    device.send(&Event::Answered {
        id: ask,
        answer: Answer::Credential(credential.clone()),
    });
    assert_eq!(seen.borrow().as_slice(), [Outcome::Done(credential)]);
}

#[test]
fn pick_contact_returns_phone_numbers_and_addresses() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(page("P").action(ask("Pick", pick_contact(), {
        let seen = Rc::clone(&seen);
        move |outcome| seen.borrow_mut().push(outcome)
    })));
    let action = device.find(Kind::Action, "Pick");
    let ask = ask_node(&device, action);
    let contact = contact();
    device.send(&Event::Answered {
        id: ask,
        answer: Answer::Contact(contact.clone()),
    });
    assert_eq!(seen.borrow().as_slice(), [Outcome::Done(contact)]);
}

#[test]
fn add_event_carries_title_start_end_and_notes() {
    let mut device = Device::page(page("P").action(ask(
        "Event",
        add_event("Dinner", at(24, 19), at(24, 21)).notes("Bring bread"),
        |_| {},
    )));
    let action = device.find(Kind::Action, "Event");
    let ask = ask_node(&device, action);
    assert_eq!(
        device.prop(ask, PropKey::Request),
        Some(&Prop::Request(oxispan_protocol::Request::AddEvent {
            title: "Dinner".into(),
            start: at(24, 19),
            end: at(24, 21),
            notes: Some("Bring bread".into()),
        }))
    );
    device.send(&Event::Answered {
        id: ask,
        answer: Answer::Nothing,
    });
}

#[test]
fn a_long_text_and_many_files_cross_the_wire() {
    let long = "a".repeat(1 << 20);
    let device = Device::page(page("P").action(ask("Share", share(long.clone()), |_| {})));
    let action = device.find(Kind::Action, "Share");
    let node = ask_node(&device, action);
    assert_eq!(
        device.prop(node, PropKey::Request),
        Some(&Prop::Request(oxispan_protocol::Request::Share {
            text: Some(long),
            address: None,
            files: Vec::new(),
        }))
    );

    drop(device);
    let seen = Rc::new(RefCell::new(Vec::<(usize, Outcome<Vec<File>>)>::new()));
    let mut device = Device::page(page("P").action(ask("Pick", pick_media(100), {
        let seen = Rc::clone(&seen);
        move |outcome| seen.borrow_mut().push((100, outcome))
    })));
    let action = device.find(Kind::Action, "Pick");
    let node = ask_node(&device, action);
    let files: Vec<File> = (0..100).map(|i| file(&format!("{i}.txt"))).collect();
    device.send(&Event::Answered {
        id: node,
        answer: Answer::Files(files.clone()),
    });
    assert_eq!(seen.borrow().as_slice(), [(100, Outcome::Done(files))]);
}

#[test]
fn an_answer_reaches_the_action_that_asked() {
    let first = Rc::new(RefCell::new(Vec::new()));
    let second = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(
        page("P")
            .action(ask("One", pick_contact(), {
                let first = Rc::clone(&first);
                move |outcome| first.borrow_mut().push(outcome)
            }))
            .action(ask("Two", sign_in("nonce"), {
                let second = Rc::clone(&second);
                move |outcome| second.borrow_mut().push(outcome)
            })),
    );
    let one = device.find(Kind::Action, "One");
    let two = device.find(Kind::Action, "Two");
    let second_ask = ask_node(&device, two);
    let credential = credential();
    device.send(&Event::Answered {
        id: second_ask,
        answer: Answer::Credential(credential.clone()),
    });
    assert!(first.borrow().is_empty());
    assert_eq!(second.borrow().as_slice(), [Outcome::Done(credential)]);
    let _ = ask_node(&device, one);
}

#[test]
fn refused_and_cancelled_answers_are_statuses() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(page("P").action(ask("Look", take_photo(), {
        let seen = Rc::clone(&seen);
        move |outcome| seen.borrow_mut().push(outcome)
    })));
    let action = device.find(Kind::Action, "Look");
    let ask = ask_node(&device, action);
    for answer in [
        Answer::Cancelled,
        Answer::Refused(Refusal::Denied),
        Answer::Refused(Refusal::Unavailable),
        Answer::Refused(Refusal::Failed),
    ] {
        device.send(&Event::Answered { id: ask, answer });
    }
    assert_eq!(
        seen.borrow().as_slice(),
        [
            Outcome::Cancelled,
            Outcome::Refused(Refusal::Denied),
            Outcome::Refused(Refusal::Unavailable),
            Outcome::Refused(Refusal::Failed),
        ]
    );
}

#[test]
fn a_credential_says_nothing_when_it_is_printed() {
    let event = Event::Answered {
        id: oxispan_protocol::NodeId(1),
        answer: Answer::Credential(credential()),
    };
    assert_eq!(
        format!("{event:?}"),
        "Answered { id: NodeId(1), answer: Credential(Credential { .. }) }"
    );
}

#[test]
fn a_name_from_another_app_cannot_lead_out_of_a_directory() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(
        page("P")
            .action(ask("Pick", pick_file(true), {
                let seen = Rc::clone(&seen);
                move |outcome| {
                    if let Outcome::Done(files) = outcome {
                        seen.borrow_mut().extend(files);
                    }
                }
            }))
            .action(ask("Shoot", take_photo(), {
                let seen = Rc::clone(&seen);
                move |outcome| {
                    if let Outcome::Done(file) = outcome {
                        seen.borrow_mut().push(file);
                    }
                }
            })),
    );
    let sent = [
        "note.txt",
        "../../settings.json",
        "/etc/hosts",
        "a/..",
        "..",
        "",
        "è/ù.txt",
    ];
    let [pick, shoot] =
        ["Pick", "Shoot"].map(|title| ask_node(&device, device.find(Kind::Action, title)));
    device.send(&Event::Answered {
        id: pick,
        answer: Answer::Files(sent.map(file).into()),
    });
    device.send(&Event::Answered {
        id: shoot,
        answer: Answer::File(file("../photo.jpg")),
    });

    let seen = seen.borrow();
    let names: Vec<&str> = seen.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "note.txt",
            "settings.json",
            "hosts",
            "file",
            "file",
            "file",
            "ù.txt",
            "photo.jpg"
        ]
    );
    assert_eq!(
        seen[1].path,
        file("../../settings.json").path,
        "only the name changes"
    );
}

#[test]
fn files_delivered_to_the_app_stay_the_apps() {
    let file = scratch("kept.txt", "hello");
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(page("P").action(ask("Pick", pick_media(1), {
        let seen = Rc::clone(&seen);
        move |outcome| seen.borrow_mut().push(outcome)
    })));
    let action = device.find(Kind::Action, "Pick");
    let ask = ask_node(&device, action);
    device.send(&Event::Answered {
        id: ask,
        answer: Answer::Files(vec![file.clone()]),
    });
    assert_eq!(
        seen.borrow().as_slice(),
        [Outcome::Done(vec![file.clone()])]
    );
    assert!(
        std::path::Path::new(&file.path).exists(),
        "a delivered file belongs to the app"
    );
    clean_up(&file);
}

#[test]
fn files_are_deleted_when_the_page_is_gone() {
    let path = Signal::new(Vec::<u8>::new());
    let mut device = Device::launch(|| {
        stack(page("Home"), &path, |_| {
            page("Ask").action(ask("Pick", pick_media(1), |_| {}))
        })
    });
    path.set(vec![1]);
    device.turn();
    let action = device.find(Kind::Action, "Pick");
    let ask = ask_node(&device, action);
    let file = scratch("gone.txt", "hello");

    path.set(Vec::new());
    device.turn();
    assert!(!device.has(Kind::Action, "Pick"));

    device.send(&Event::Answered {
        id: ask,
        answer: Answer::Files(vec![file.clone()]),
    });
    assert!(
        !std::path::Path::new(&file.path).exists(),
        "the core deletes files whose answer has no listener"
    );
    clean_up(&file);
}

#[test]
fn a_wrong_shaped_answer_is_refused_and_its_files_deleted() {
    let file = scratch("wrong.txt", "hello");
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(page("P").action(ask("Share", share("hello"), {
        let seen = Rc::clone(&seen);
        move |outcome| seen.borrow_mut().push(outcome)
    })));
    let action = device.find(Kind::Action, "Share");
    let node = ask_node(&device, action);
    device.send(&Event::Answered {
        id: node,
        answer: Answer::Files(vec![file.clone()]),
    });
    assert_eq!(
        seen.borrow().as_slice(),
        [Outcome::Refused(Refusal::Failed)]
    );
    assert!(
        !std::path::Path::new(&file.path).exists(),
        "files of a refused answer are not left behind"
    );
    clean_up(&file);
    drop(device);

    let single = scratch("single.txt", "hello");
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(page("P").action(ask("Share", share("hello"), {
        let seen = Rc::clone(&seen);
        move |outcome| seen.borrow_mut().push(outcome)
    })));
    let node = ask_node(&device, device.find(Kind::Action, "Share"));
    device.send(&Event::Answered {
        id: node,
        answer: Answer::File(single.clone()),
    });
    assert_eq!(
        seen.borrow().as_slice(),
        [Outcome::Refused(Refusal::Failed)]
    );
    assert!(
        !std::path::Path::new(&single.path).exists(),
        "a single file of a refused answer is not left behind"
    );
    clean_up(&single);
}

fn nothing<O>(request: &Request<(), O>) {
    assert_eq!(request.receive(&Answer::Nothing), Some(Outcome::Done(())));
    assert_eq!(
        request.receive(&Answer::Cancelled),
        Some(Outcome::Cancelled)
    );
    assert_eq!(
        request.receive(&Answer::Refused(Refusal::Denied)),
        Some(Outcome::Refused(Refusal::Denied))
    );
    assert_eq!(request.receive(&Answer::Files(Vec::new())), None);
    assert_eq!(request.receive(&Answer::File(file("x"))), None);
}

fn files<O>(request: &Request<Vec<File>, O>, file: &File) {
    assert_eq!(
        request.receive(&Answer::Files(vec![file.clone()])),
        Some(Outcome::Done(vec![file.clone()]))
    );
    assert_eq!(
        request.receive(&Answer::Cancelled),
        Some(Outcome::Cancelled)
    );
    assert_eq!(
        request.receive(&Answer::Refused(Refusal::Unavailable)),
        Some(Outcome::Refused(Refusal::Unavailable))
    );
    assert_eq!(request.receive(&Answer::Nothing), None);
    assert_eq!(request.receive(&Answer::File(file.clone())), None);
}

fn one<O>(request: &Request<File, O>, file: &File) {
    assert_eq!(
        request.receive(&Answer::File(file.clone())),
        Some(Outcome::Done(file.clone()))
    );
    assert_eq!(
        request.receive(&Answer::Cancelled),
        Some(Outcome::Cancelled)
    );
    assert_eq!(request.receive(&Answer::Nothing), None);
    assert_eq!(request.receive(&Answer::Files(vec![file.clone()])), None);
}

#[test]
fn every_request_maps_only_the_answer_it_asks_for() {
    let file = file("file.txt");
    let contact = contact();
    let place = place();
    nothing(&share("hi").into());
    nothing(&browse("https://example.com"));
    nothing(&compose_mail().to("a@b.c").into());
    nothing(&compose_message().to("+1").into());
    nothing(&show_contact(contact.clone()));
    nothing(&add_event("Dinner", at(24, 19), at(24, 21)).into());
    nothing(&preview(file.clone(), []));
    nothing(&add_pass(file.clone()));
    nothing(&define("word"));
    nothing(&show_place(place.clone()));
    nothing(&look_around(place.clone()));
    files(&pick_media(1), &file);
    files(&pick_file(false), &file);
    files(&scan(), &file);
    one(&take_photo(), &file);
    one(&edit_video(file.clone()), &file);
    assert_eq!(
        pick_contact().receive(&Answer::Contact(contact.clone())),
        Some(Outcome::Done(contact))
    );
    assert_eq!(pick_contact().receive(&Answer::Nothing), None);
    assert_eq!(
        current_location().receive(&Answer::Place(place.clone())),
        Some(Outcome::Done(place))
    );
    assert_eq!(current_location().receive(&Answer::Nothing), None);
    let credential = credential();
    assert_eq!(
        sign_in("nonce").receive(&Answer::Credential(credential.clone())),
        Some(Outcome::Done(credential))
    );
    assert_eq!(sign_in("nonce").receive(&Answer::Nothing), None);
}

#[test]
fn only_ios_actions_say_what_the_other_system_shows() {
    let nothing = Device::page(
        page("P").action(
            ask("Define", define("serendipity"), |_| {})
                .symbol(Symbol::Info)
                .nowhere_else(),
        ),
    );
    let action = nothing.find(Kind::Action, "Define");
    assert_eq!(
        nothing.prop(action, PropKey::Symbol),
        Some(&Prop::Symbol(Symbol::Info))
    );
    assert!(nothing.has(Kind::Elsewhere, ""));
    drop(nothing);

    let fallback = Device::page(page("P").action(
        ask("Where", current_location(), |_| {}).elsewhere(oxispan::action("Locate", || {})),
    ));
    let elsewhere = fallback.find(Kind::Elsewhere, "");
    let view = fallback.screen.view(elsewhere).expect("elsewhere node");
    assert_eq!(view.children().len(), 1);
}

#[test]
fn every_only_ios_action_delivers_its_answer() {
    let file = file("clip.mov");
    let place = place();
    let define_seen = Rc::new(RefCell::new(Vec::new()));
    let edit_seen = Rc::new(RefCell::new(Vec::new()));
    let place_seen = Rc::new(RefCell::new(Vec::new()));
    let look_seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(
        page("P")
            .action(
                ask("Define", define("word"), {
                    let seen = Rc::clone(&define_seen);
                    move |outcome| seen.borrow_mut().push(outcome)
                })
                .nowhere_else(),
            )
            .action(
                ask("Edit", edit_video(file.clone()), {
                    let seen = Rc::clone(&edit_seen);
                    move |outcome| seen.borrow_mut().push(outcome)
                })
                .nowhere_else(),
            )
            .action(
                ask("Show", show_place(place.clone()), {
                    let seen = Rc::clone(&place_seen);
                    move |outcome| seen.borrow_mut().push(outcome)
                })
                .nowhere_else(),
            )
            .action(
                ask("Look", look_around(place), {
                    let seen = Rc::clone(&look_seen);
                    move |outcome| seen.borrow_mut().push(outcome)
                })
                .nowhere_else(),
            ),
    );
    for title in ["Define", "Show", "Look"] {
        let action = device.find(Kind::Action, title);
        let ask = ask_node(&device, action);
        device.send(&Event::Answered {
            id: ask,
            answer: Answer::Nothing,
        });
    }
    let action = device.find(Kind::Action, "Edit");
    let ask = ask_node(&device, action);
    device.send(&Event::Answered {
        id: ask,
        answer: Answer::File(file.clone()),
    });
    assert_eq!(define_seen.borrow().as_slice(), [Outcome::Done(())]);
    assert_eq!(edit_seen.borrow().as_slice(), [Outcome::Done(file)]);
    assert_eq!(place_seen.borrow().as_slice(), [Outcome::Done(())]);
    assert_eq!(look_seen.borrow().as_slice(), [Outcome::Done(())]);
}

#[test]
fn a_place_comes_back_from_the_only_ios_location_action() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(
        page("P").action(
            ask("Where", current_location(), {
                let seen = Rc::clone(&seen);
                move |outcome| seen.borrow_mut().push(outcome)
            })
            .nowhere_else(),
        ),
    );
    let action = device.find(Kind::Action, "Where");
    let ask = ask_node(&device, action);
    let place = place();
    device.send(&Event::Answered {
        id: ask,
        answer: Answer::Place(place.clone()),
    });
    assert_eq!(seen.borrow().as_slice(), [Outcome::Done(place)]);
}

#[test]
fn an_answer_is_dropped_when_its_page_left_in_the_same_turn() {
    let path = Signal::new(vec![()]);
    let heard = Rc::new(Cell::new(false));
    let listener = Rc::clone(&heard);
    let mut device = Device::launch(|| {
        stack(page("Home"), &path, move |()| {
            let heard = Rc::clone(&listener);
            page("Pushed").action(ask("Pick", pick_file(false), move |_| heard.set(true)))
        })
    });
    let ask = ask_node(&device, device.find(Kind::Action, "Pick"));

    path.set(Vec::new());
    device.app.dispatch(&Event::Answered {
        id: ask,
        answer: Answer::Cancelled,
    });
    device.turn();

    assert!(!heard.get());
}
