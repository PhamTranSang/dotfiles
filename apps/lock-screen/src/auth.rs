//! Checks the password of the current user with PAM.

use std::ffi::{CStr, CString};

use gtk::glib;
use pam_client2::{Context, ConversationHandler, ErrorCode, Flag};

/// The rules of a console login, which gtklock uses too.
const SERVICE: &str = "login";

struct Conversation {
    password: CString,
    /// What the modules had to say, such as "The account is locked".
    messages: Vec<String>,
}

impl ConversationHandler for Conversation {
    fn prompt_echo_on(&mut self, _prompt: &CStr) -> Result<CString, ErrorCode> {
        Ok(self.password.clone())
    }

    fn prompt_echo_off(&mut self, _prompt: &CStr) -> Result<CString, ErrorCode> {
        Ok(self.password.clone())
    }

    fn text_info(&mut self, message: &CStr) {
        self.messages.push(message.to_string_lossy().into_owned());
    }

    fn error_msg(&mut self, message: &CStr) {
        self.text_info(message);
    }
}

/// Blocks, for some seconds after a wrong password. The error is for the user.
pub fn check(password: &str) -> Result<(), String> {
    let wrong = || String::from("Wrong password");
    let conversation = Conversation {
        password: CString::new(password).map_err(|_| wrong())?,
        messages: Vec::new(),
    };
    let user = glib::user_name();
    let user = user.to_str().ok_or("The user name is not valid text")?;
    let mut context = Context::new(SERVICE, Some(user), conversation)
        .map_err(|error| format!("PAM does not start: {error}"))?;
    match context.authenticate(Flag::NONE) {
        Ok(()) => {
            // Renews tickets such as Kerberos. The password was right either way.
            let _ = context.reinitialize_credentials(Flag::NONE);
            Ok(())
        }
        Err(error) => {
            let messages = &context.conversation().messages;
            Err(if !messages.is_empty() {
                messages.join("\n")
            } else if error.code() == ErrorCode::AUTH_ERR {
                wrong()
            } else {
                format!("Cannot check the password: {error}")
            })
        }
    }
}
