//! Global shortcuts, which KDE keeps. A person can change them in its System Settings too.

use std::future::poll_fn;
use std::pin::Pin;

use anyhow::Result;
use zbus::export::futures_core::Stream as _;
use zbus::{MatchRule, MessageStream, block_on, message};

use super::Plasma;

const SERVICE: (&str, &str) = ("org.kde.kglobalaccel", "/kglobalaccel");
const INTERFACE: &str = "org.kde.KGlobalAccel";
/// sdich in the list of KDE.
const COMPONENT: &str = "sdich";
/// Flags of `setShortcut`.
const IS_PRESENT: u32 = 2;
const NO_AUTOLOADING: u32 = 4;
const IS_DEFAULT: u32 = 8;

/// Something a shortcut does: the command, and its name in KDE's settings.
#[derive(Clone, Copy)]
pub struct Action<'a> {
    pub command: &'a str,
    pub name: &'a str,
}

impl Action<'_> {
    /// A list, because an array would go over the bus as a struct.
    fn id(&self) -> Vec<&str> {
        vec![COMPONENT, self.command, "sdich", self.name]
    }
}

/// The action that has a key, and the program it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owner {
    pub action: String,
    pub program: String,
}

/// Unique name and name of the action, of its program and of its context, then keys.
type Entry = (
    String,
    String,
    String,
    String,
    String,
    String,
    Vec<i32>,
    Vec<i32>,
);

impl Plasma {
    fn accel<B, R>(&self, method: &str, body: &B) -> Result<R>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
        R: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        self.call(SERVICE, INTERFACE, method, body)
    }

    /// Whether KDE has known the action before.
    pub fn knows(&self, action: Action) -> Result<bool> {
        let known: Vec<Vec<String>> = self.accel("allActionsForComponent", &(action.id(),))?;
        Ok(known
            .iter()
            .any(|id| id.get(1).is_some_and(|command| command == action.command)))
    }

    /// Makes the shortcut work. A new action gets the key `first`, an old one keeps what it has.
    pub fn register(&self, action: Action, first: i32) -> Result<Option<i32>> {
        let () = self.accel("doRegister", &(action.id(),))?;
        let _: Vec<i32> = self.accel("setShortcut", &(action.id(), vec![first], IS_DEFAULT))?;
        let keys: Vec<i32> = self.accel("setShortcut", &(action.id(), vec![first], IS_PRESENT))?;
        Ok(first_of(&keys))
    }

    pub fn shortcut(&self, action: Action) -> Result<Option<i32>> {
        let keys: Vec<i32> = self.accel("shortcut", &(action.id(),))?;
        Ok(first_of(&keys))
    }

    /// Gives the action another key. False when KDE did not do it.
    pub fn set_shortcut(&self, action: Action, key: i32) -> Result<bool> {
        let flags = IS_PRESENT | NO_AUTOLOADING;
        let keys: Vec<i32> = self.accel("setShortcut", &(action.id(), vec![key], flags))?;
        Ok(first_of(&keys) == Some(key))
    }

    /// Who has the key, apart from sdich.
    pub fn owner(&self, key: i32) -> Result<Option<Owner>> {
        // A key sequence has four places, and 0 asks for an equal one.
        let entries: Vec<Entry> =
            self.accel("globalShortcutsByKey", &((vec![key, 0, 0, 0],), (0_i32,)))?;
        Ok(entries
            .into_iter()
            .find(|entry| entry.2 != COMPONENT)
            .map(|entry| Owner {
                action: entry.1,
                program: entry.3,
            }))
    }

    /// Calls `pressed` with the command of each shortcut that is pressed.
    pub fn listen(&self, pressed: impl Fn(&str) + Send + 'static) -> Result<()> {
        let rule = MatchRule::builder()
            .msg_type(message::Type::Signal)
            .sender(SERVICE.0)
            .interface("org.kde.kglobalaccel.Component")
            .member("globalShortcutPressed")
            .arg(0, COMPONENT)
            .build()?;
        let mut presses = block_on(MessageStream::for_match_rule(rule, &self.bus, None))?;
        std::thread::spawn(move || {
            block_on(async {
                while let Some(message) =
                    poll_fn(|context| Pin::new(&mut presses).poll_next(context)).await
                {
                    let Ok(message) = message else { continue };
                    let body = message.body();
                    if let Ok((_, command, _)) = body.deserialize::<(&str, &str, i64)>() {
                        pressed(command);
                    }
                }
            });
        });
        Ok(())
    }
}

/// KDE writes 0 where there is no key.
fn first_of(keys: &[i32]) -> Option<i32> {
    keys.first().copied().filter(|key| *key != 0)
}
