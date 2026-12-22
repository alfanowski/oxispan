//! Asking the system: the request on the wire, the answer back, and the files
//! a screen leaves behind.

mod device;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use device::Device;
use ferrux::{
    Contact, File, Outcome, PageAction, Place, Refusal, Request, Signal, Symbol, add_event,
    add_pass, ask, browse, compose_mail, compose_message, confirm, current_location, define,
    edit_video, look_around, page, pay, pick_contact, pick_file, pick_media, preview, scan, share,
    show_contact, show_place, sign_in, stack, take_photo,
};
use ferrux_protocol::{Answer, Event, Kind, Prop, PropKey};

fn scratch(name: &str, content: &str) -> File {
    let directory = std::env::temp_dir().join(format!("ferrux-ask-{}-{name}", std::process::id()));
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

fn ask_node(device: &Device, action: ferrux_protocol::NodeId) -> ferrux_protocol::NodeId {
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
    let file = File {
        path: "/tmp/ferrux/file".into(),
        content_type: "text/plain".into(),
        name: "file.txt".into(),
    };
    let contact = Contact {
        identifier: "c1".into(),
        name: "Ada".into(),
    };
    assert_eq!(
        request_tag(ask(
            "t",
            share()
                .text("hi")
                .address("https://e")
                .files([file.clone()]),
            |_| {}
        )),
        0
    );
    assert_eq!(request_tag(ask("t", browse("https://e"), |_| {})), 1);
    assert_eq!(request_tag(ask("t", pick_media().up_to(5), |_| {})), 2);
    assert_eq!(request_tag(ask("t", take_photo(), |_| {})), 3);
    assert_eq!(request_tag(ask("t", pick_file().multiple(), |_| {})), 4);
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
    assert_eq!(request_tag(ask("t", add_event(), |_| {})), 10);
    assert_eq!(request_tag(ask("t", preview([file.clone()]), |_| {})), 11);
    assert_eq!(request_tag(ask("t", sign_in(), |_| {})), 12);
    assert_eq!(
        request_tag(ask("t", pay("merchant", "Order", 12.5, "EUR"), |_| {})),
        13
    );
    assert_eq!(request_tag(ask("t", add_pass(file), |_| {})), 14);
}

#[test]
fn every_only_ios_request_has_its_tag() {
    let file = File {
        path: "/tmp/ferrux/clip.mov".into(),
        content_type: "video/quicktime".into(),
        name: "clip.mov".into(),
    };
    let place = Place {
        name: "Harbour".into(),
        latitude: 45.0,
        longitude: 9.0,
    };
    assert_eq!(request_tag(define("t", "word", |_| {}).nowhere_else()), 15);
    assert_eq!(
        request_tag(current_location("t", |_| {}).nowhere_else()),
        16
    );
    assert_eq!(
        request_tag(edit_video("t", file, |_| {}).nowhere_else()),
        17
    );
    assert_eq!(
        request_tag(show_place("t", place.clone(), |_| {}).nowhere_else()),
        18
    );
    assert_eq!(
        request_tag(look_around("t", place, |_| {}).nowhere_else()),
        19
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
            ask("Add a photo", pick_media().up_to(5), answered)
                .symbol(Symbol::Add)
                .role(ferrux::Role::Primary)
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
        Some(&Prop::Role(ferrux::Role::Primary))
    );
    assert_eq!(
        device.prop(action, PropKey::Enabled),
        Some(&Prop::Enabled(true))
    );
    device.find(Kind::Confirm, "Add photos?");
    let ask = ask_node(&device, action);
    assert_eq!(
        device.prop(ask, PropKey::Request),
        Some(&Prop::Request(ferrux_protocol::Request::PickMedia {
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
fn an_answer_reaches_the_action_that_asked() {
    let first = Rc::new(RefCell::new(Vec::new()));
    let second = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(
        page("P")
            .action(ask("One", pick_contact(), {
                let first = Rc::clone(&first);
                move |outcome| first.borrow_mut().push(outcome)
            }))
            .action(ask("Two", sign_in(), {
                let second = Rc::clone(&second);
                move |outcome| second.borrow_mut().push(outcome)
            })),
    );
    let one = device.find(Kind::Action, "One");
    let two = device.find(Kind::Action, "Two");
    let second_ask = ask_node(&device, two);
    let credential = ferrux_protocol::Credential {
        identifier: "user".into(),
        name: Some("Ada".into()),
        email: None,
        token: Some("token".into()),
    };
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
fn files_delivered_to_the_app_stay_the_apps() {
    let file = scratch("kept.txt", "hello");
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(page("P").action(ask("Pick", pick_media(), {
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
    let mut device = Device::launch(&stack(page("Home"), &path, |_| {
        page("Ask").action(ask("Pick", pick_media(), |_| {}))
    }));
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
    let mut device = Device::page(page("P").action(ask("Share", share().text("hello"), {
        let seen = Rc::clone(&seen);
        move |outcome| seen.borrow_mut().push(outcome)
    })));
    let action = device.find(Kind::Action, "Share");
    let ask = ask_node(&device, action);
    device.send(&Event::Answered {
        id: ask,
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
}

fn nothing<R: Request<Answer = ()>>(request: &R) {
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
}

fn files<R: Request<Answer = Vec<File>>>(request: &R, file: &File) {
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
}

#[test]
fn every_request_maps_only_the_answer_it_asks_for() {
    let file = File {
        path: "/tmp/ferrux/file".into(),
        content_type: "text/plain".into(),
        name: "file.txt".into(),
    };
    let contact = Contact {
        identifier: "c1".into(),
        name: "Ada".into(),
    };
    nothing(&share().text("hi"));
    nothing(&browse("https://example.com"));
    nothing(&compose_mail().to("a@b.c"));
    nothing(&compose_message().to("+1"));
    nothing(&show_contact(contact.clone()));
    nothing(&add_event());
    nothing(&preview([file.clone()]));
    nothing(&pay("merchant", "Order", 1.5, "EUR"));
    nothing(&add_pass(file.clone()));
    files(&take_photo(), &file);
    files(&pick_file(), &file);
    files(&pick_media(), &file);
    files(&scan(), &file);
    assert_eq!(
        pick_contact().receive(&Answer::Contact(contact.clone())),
        Some(Outcome::Done(contact))
    );
    assert_eq!(pick_contact().receive(&Answer::Nothing), None);
    let credential = ferrux_protocol::Credential {
        identifier: "u1".into(),
        name: None,
        email: Some("a@b.c".into()),
        token: Some("token".into()),
    };
    assert_eq!(
        sign_in().receive(&Answer::Credential(credential.clone())),
        Some(Outcome::Done(credential))
    );
    assert_eq!(sign_in().receive(&Answer::Nothing), None);
}

#[test]
fn only_ios_actions_say_what_the_other_system_shows() {
    let nothing = Device::page(
        page("P").action(
            define("Define", "serendipity", |_| {})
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

    let fallback = Device::page(
        page("P")
            .action(current_location("Where", |_| {}).elsewhere(ferrux::action("Locate", || {}))),
    );
    let elsewhere = fallback.find(Kind::Elsewhere, "");
    let view = fallback.screen.view(elsewhere).expect("elsewhere node");
    assert_eq!(view.children().len(), 1);
}

#[test]
fn every_only_ios_action_delivers_its_answer() {
    let file = File {
        path: "/tmp/ferrux/clip.mov".into(),
        content_type: "video/quicktime".into(),
        name: "clip.mov".into(),
    };
    let place = Place {
        name: "Harbour".into(),
        latitude: 45.0,
        longitude: 9.0,
    };
    let define_seen = Rc::new(RefCell::new(Vec::new()));
    let edit_seen = Rc::new(RefCell::new(Vec::new()));
    let place_seen = Rc::new(RefCell::new(Vec::new()));
    let look_seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(
        page("P")
            .action(
                define("Define", "word", {
                    let seen = Rc::clone(&define_seen);
                    move |outcome| seen.borrow_mut().push(outcome)
                })
                .nowhere_else(),
            )
            .action(
                edit_video("Edit", file.clone(), {
                    let seen = Rc::clone(&edit_seen);
                    move |outcome| seen.borrow_mut().push(outcome)
                })
                .nowhere_else(),
            )
            .action(
                show_place("Show", place.clone(), {
                    let seen = Rc::clone(&place_seen);
                    move |outcome| seen.borrow_mut().push(outcome)
                })
                .nowhere_else(),
            )
            .action(
                look_around("Look", place, {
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
        answer: Answer::Files(vec![file.clone()]),
    });
    assert_eq!(define_seen.borrow().as_slice(), [Outcome::Done(())]);
    assert_eq!(edit_seen.borrow().as_slice(), [Outcome::Done(vec![file])]);
    assert_eq!(place_seen.borrow().as_slice(), [Outcome::Done(())]);
    assert_eq!(look_seen.borrow().as_slice(), [Outcome::Done(())]);
}

#[test]
fn a_place_comes_back_from_the_only_ios_location_action() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut device = Device::page(
        page("P").action(
            current_location("Where", {
                let seen = Rc::clone(&seen);
                move |outcome| seen.borrow_mut().push(outcome)
            })
            .nowhere_else(),
        ),
    );
    let action = device.find(Kind::Action, "Where");
    let ask = ask_node(&device, action);
    let place = Place {
        name: "Harbour".into(),
        latitude: 45.0,
        longitude: 9.0,
    };
    device.send(&Event::Answered {
        id: ask,
        answer: Answer::Place(place.clone()),
    });
    assert_eq!(seen.borrow().as_slice(), [Outcome::Done(place)]);
}
