//! Children that come and go with a value, in the order they were declared.

mod device;

use device::Device;
use oxispan::{Signal, notice, page};

use oxispan_protocol::Kind;

#[test]
fn sheets_and_notices_stand_in_declared_order() {
    let first_sheet = Signal::new(Some(1_u8));
    let second_sheet = Signal::new(Some(2_u8));
    let first_notice = Signal::new(None::<u8>);
    let second_notice = Signal::new(Some(2_u8));
    let mut device = Device::page(
        page("P")
            .sheet(&first_sheet, |number| page(format!("First {number}")))
            .sheet(&second_sheet, |number| page(format!("Second {number}")))
            .notice(&first_notice, |number| notice(format!("First {number}")))
            .notice(&second_notice, |number| notice(format!("Second {number}"))),
    );
    let page_id = device.find(Kind::Page, "P");
    let titles = |device: &Device, kind: Kind| -> Vec<String> {
        device
            .screen
            .view(page_id)
            .unwrap()
            .children()
            .iter()
            .filter_map(|id| {
                let view = device.screen.view(*id).unwrap();
                if view.kind() != kind {
                    return None;
                }
                if kind == Kind::Sheet {
                    let child = view.children()[0];
                    Some(device.screen.view(child).unwrap().title().to_owned())
                } else {
                    Some(view.title().to_owned())
                }
            })
            .collect()
    };
    assert_eq!(titles(&device, Kind::Sheet), ["First 1", "Second 2"]);
    assert_eq!(titles(&device, Kind::Notice), ["Second 2"]);

    first_notice.set(Some(1));
    device.turn();
    assert_eq!(titles(&device, Kind::Notice), ["First 1", "Second 2"]);

    first_sheet.set(Some(3));
    second_notice.set(Some(3));
    device.turn();
    assert_eq!(titles(&device, Kind::Sheet), ["First 3", "Second 2"]);
    assert_eq!(titles(&device, Kind::Notice), ["First 1", "Second 3"]);
}
