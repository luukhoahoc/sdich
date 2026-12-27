//! Questions to other apps.

use std::ptr::NonNull;

use objc2_app_kit::NSWorkspace;
use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFRetained, CFString, CFType};

/// An app that hangs must not hang sdich.
const ANSWER_TIME: f32 = 0.8;

pub fn front_app() -> Option<CFRetained<AXUIElement>> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let app = unsafe { AXUIElement::new_application(app.processIdentifier()) };
    unsafe { app.set_messaging_timeout(ANSWER_TIME) };
    Some(app)
}

pub fn attribute(element: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut value: *const CFType = std::ptr::null();
    let error = unsafe {
        element.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut value))
    };
    if error != AXError::Success {
        return None;
    }
    // The function gives its value away, so it is released here.
    NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })
}

pub fn text_of(element: &AXUIElement, name: &'static str) -> Option<String> {
    let text = attribute(element, name)?.downcast::<CFString>().ok()?;
    Some(text.to_string())
}

pub fn element_of(element: &AXUIElement, name: &'static str) -> Option<CFRetained<AXUIElement>> {
    let element = attribute(element, name)?.downcast::<AXUIElement>().ok()?;
    unsafe { element.set_messaging_timeout(ANSWER_TIME) };
    Some(element)
}
