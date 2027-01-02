use gtk::glib::variant::{ObjectPath, ToVariant};

use super::{Call, code, read_call};
use crate::models::bluetooth::{Pairing, Prompt};

#[test]
fn asks_only_for_the_device_that_is_paired() {
    let device = ObjectPath::try_from("/org/bluez/hci0/dev_1").unwrap();
    let pairing = |path: &str, keyboard| Pairing {
        path: path.to_owned(),
        keyboard,
    };
    let phone = pairing(device.as_str(), false);
    let args = (&device, 42u32).to_variant();
    assert_eq!(
        read_call("RequestConfirmation", &args, Some(&phone)),
        Call::Ask(Prompt::Confirm(Some("000042".into())))
    );
    assert_eq!(
        read_call("DisplayPasskey", &args, Some(&phone)),
        Call::Show(Some(Prompt::Show("000042".into())), None)
    );
    let other = pairing("/org/bluez/hci0/dev_2", false);
    for pairing in [None, Some(&other)] {
        assert!(matches!(
            read_call("RequestConfirmation", &args, pairing),
            Call::Refuse(_)
        ));
    }
    assert_eq!(read_call("Cancel", &().to_variant(), None), Call::Stop);

    let args = (&device,).to_variant();
    assert_eq!(
        read_call("RequestPinCode", &args, Some(&phone)),
        Call::Ask(Prompt::Enter { digits: false })
    );
    // The code that is shown is the one that BlueZ gets.
    let keyboard = pairing(device.as_str(), true);
    let call = read_call("RequestPinCode", &args, Some(&keyboard));
    let Call::Show(Some(Prompt::Show(pin)), Some(reply)) = call else {
        panic!("{call:?}");
    };
    assert_eq!(reply.get::<(String,)>(), Some((pin,)));
}

#[test]
fn waits_for_a_usable_code() {
    assert_eq!(code("", false), None);
    assert_eq!(code("12a", true), None);
    assert_eq!(code("0042", true), Some((42u32,).to_variant()));
    assert_eq!(code("0042", false), Some(("0042",).to_variant()));
}
