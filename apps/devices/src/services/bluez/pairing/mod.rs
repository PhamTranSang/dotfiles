//! Pairing: the agent that BlueZ asks for codes.

use gtk::glib::variant::{ObjectPath, ToVariant, Variant};
use gtk::{gio, glib};

use super::DEVICE;
use crate::models::bluetooth::{Pairing, Prompt};
use crate::services::bus::Service;

const AGENT_PATH: &str = "/local/dotfiles/QuickPanel/Agent";
const AGENT_MANAGER: &str = "org.bluez.AgentManager1";
const REJECTED: &str = "org.bluez.Error.Rejected";

const PAIR_TIMEOUT_MS: i32 = 90_000;

const AGENT_XML: &str = "<node><interface name='org.bluez.Agent1'>
<method name='Release'/>
<method name='RequestPinCode'><arg type='o' direction='in'/><arg type='s' direction='out'/></method>
<method name='DisplayPinCode'><arg type='o' direction='in'/><arg type='s' direction='in'/></method>
<method name='RequestPasskey'><arg type='o' direction='in'/><arg type='u' direction='out'/></method>
<method name='DisplayPasskey'><arg type='o' direction='in'/><arg type='u' direction='in'/><arg type='q' direction='in'/></method>
<method name='RequestConfirmation'><arg type='o' direction='in'/><arg type='u' direction='in'/></method>
<method name='RequestAuthorization'><arg type='o' direction='in'/></method>
<method name='AuthorizeService'><arg type='o' direction='in'/><arg type='s' direction='in'/></method>
<method name='Cancel'/>
</interface></node>";

/// What a call of BlueZ needs.
#[derive(Debug, PartialEq)]
pub enum Call {
    /// Nothing more to ask.
    Stop,
    Accept,
    Refuse(&'static str),
    /// Something to show, and the reply, which does not wait for the user.
    Show(Option<Prompt>, Option<Variant>),
    Ask(Prompt),
}

/// Lets BlueZ call `on_call`. Once for each connection to the bus.
pub fn export(
    bus: &Service,
    on_call: impl Fn(&str, &Variant, gio::DBusMethodInvocation) + 'static,
) -> Result<(), glib::Error> {
    let node = gio::DBusNodeInfo::for_xml(AGENT_XML)?;
    let interface = node
        .lookup_interface("org.bluez.Agent1")
        .expect("defined in AGENT_XML");
    bus.bus
        .register_object(AGENT_PATH, &interface)
        .method_call(move |_, _, _, _, method, args, invocation| {
            on_call(method, &args, invocation);
        })
        .build()?;
    Ok(())
}

/// Meanwhile BlueZ may call the agent.
pub async fn pair(bus: &Service, device: &str) -> Result<(), glib::Error> {
    let agent = ObjectPath::try_from(AGENT_PATH).expect("valid object path");
    let args = (&agent, "KeyboardDisplay").to_variant();
    let manager = "/org/bluez";
    bus.call(manager, AGENT_MANAGER, "RegisterAgent", Some(args), 10_000)
        .await?;
    let paired = bus
        .call(device, DEVICE, "Pair", None, PAIR_TIMEOUT_MS)
        .await;
    let args = (agent,).to_variant();
    let _ = bus
        .call(
            manager,
            AGENT_MANAGER,
            "UnregisterAgent",
            Some(args),
            10_000,
        )
        .await;
    paired?;
    // Trusted devices may reconnect on their own.
    bus.set(device, DEVICE, "Trusted", true).await?;
    Ok(())
}

/// `pairing` is the only device that may ask for something.
pub fn read_call(method: &str, args: &Variant, pairing: Option<&Pairing>) -> Call {
    if matches!(method, "Release" | "Cancel") {
        return Call::Stop;
    }
    let device = args.try_child_value(0).and_then(|v| v.get::<ObjectPath>());
    let Some(pairing) = pairing.filter(|p| device.is_some_and(|d| d.as_str() == p.path)) else {
        return Call::Refuse("Unexpected Bluetooth device");
    };
    let code = args.try_child_value(1);
    let passkey = || {
        code.as_ref()
            .and_then(Variant::get::<u32>)
            .map(|c| format!("{c:06}"))
    };
    match method {
        // Old keyboards: we choose the PIN and the user types it there.
        "RequestPinCode" if pairing.keyboard => {
            let pin = format!("{:06}", glib::random_int_range(0, 1_000_000));
            let reply = (pin.as_str(),).to_variant();
            Call::Show(Some(Prompt::Show(pin)), Some(reply))
        }
        "RequestPinCode" => Call::Ask(Prompt::Enter { digits: false }),
        "RequestPasskey" => Call::Ask(Prompt::Enter { digits: true }),
        "RequestConfirmation" => Call::Ask(Prompt::Confirm(passkey())),
        "RequestAuthorization" => Call::Ask(Prompt::Confirm(None)),
        "DisplayPinCode" | "DisplayPasskey" => {
            let pin = code.as_ref().and_then(Variant::get::<String>);
            Call::Show(pin.or_else(passkey).map(Prompt::Show), None)
        }
        "AuthorizeService" => Call::Accept,
        _ => Call::Refuse("Unsupported pairing request"),
    }
}

/// The reply with a code that the user typed, or `None` while it is not usable.
pub fn code(text: &str, digits: bool) -> Option<Variant> {
    if digits {
        text.parse::<u32>().ok().map(|code| (code,).to_variant())
    } else {
        (!text.is_empty()).then(|| (text,).to_variant())
    }
}

pub fn refuse(invocation: gio::DBusMethodInvocation, reason: &str) {
    invocation.return_dbus_error(REJECTED, reason);
}

#[cfg(test)]
mod tests;
