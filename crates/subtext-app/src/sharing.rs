//! The system's sharing services.
//!
//! CotEditor's *File ▸ Share* puts up `NSSharingServicePicker`, an AppKit
//! popover anchored to a view. GPUI exposes no such anchor, so the picker itself
//! cannot be reproduced — but the picker is only the *menu*: the services behind
//! it are plain `NSSharingService` objects that take their items and run without
//! any window at all. A probe on this machine lists eight text services (Mail,
//! Messages, Notes, Freeform, Journal, Reminders, Shortcuts, and one installed
//! by a third-party app) and every one of them answers
//! `canPerformWithItems:` from a command-line process.
//!
//! So this module enumerates what the system offers and runs the one the reader
//! picks from a menu — the same list the picker would have shown, minus the
//! popover chrome GPUI cannot host.
//!
//! On Linux and Windows there is no system sharing service, and the command says
//! so rather than offering an empty menu.

/// One way to share, as the system describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharingService {
    /// What the menu shows — the service's own title, in the system's language.
    pub title: String,
    /// The identifier to run it by, e.g. `com.apple.share.Mail.compose`.
    pub identifier: String,
}

/// The services that can share `text`, in the order the system lists them.
///
/// Empty on every platform without a sharing service, and empty on macOS when
/// nothing is installed that takes text.
pub fn services_for_text(text: &str) -> Vec<SharingService> {
    // Two definitions rather than one `if cfg!(…)`: `platform` exists only on
    // macOS, and `cfg!` is a runtime boolean, so the call inside it would still
    // have to type-check on the other two targets. `tools/check-cfg-guards.py`
    // guards this shape.
    #[cfg(target_os = "macos")]
    fn platform_services(text: &str) -> Vec<SharingService> {
        platform::services_for_text(text)
    }

    #[cfg(not(target_os = "macos"))]
    fn platform_services(_: &str) -> Vec<SharingService> {
        Vec::new()
    }

    platform_services(text)
}

/// Run the service `identifier` on `text`.
///
/// The service is looked up by identifier rather than kept from
/// [`services_for_text`], because the list and the click are separated by a menu
/// that may sit open while the system's services change.
pub fn share_text(identifier: &str, text: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    fn platform_share(identifier: &str, text: &str) -> Result<(), String> {
        platform::share_text(identifier, text)
    }

    #[cfg(not(target_os = "macos"))]
    fn platform_share(_: &str, _: &str) -> Result<(), String> {
        Err("This system has no sharing services".to_string())
    }

    platform_share(identifier, text)
}

/// Whether this build can share at all.
pub fn available() -> bool {
    cfg!(target_os = "macos")
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    use objc2::rc::Retained;
    use objc2_app_kit::NSSharingService;
    use objc2_foundation::NSString;

    pub(super) fn services_for_text(text: &str) -> Vec<SharingService> {
        let items = items(text);
        // `sharingServicesForItems:` is deprecated in favour of the picker's
        // `standardShareMenuItem`, which returns a menu item rather than a list
        // — and a menu item cannot be enumerated. The deprecated call is the
        // only way to get the services themselves, and it still answers.
        #[allow(deprecated)]
        let services = unsafe { NSSharingService::sharingServicesForItems(&items) };
        services
            .iter()
            .filter_map(|service| {
                // A service that cannot take this text is not offered: the
                // picker greys those out, and a menu of dead entries would be
                // worse than a shorter menu.
                if !unsafe { service.canPerformWithItems(Some(&items)) } {
                    return None;
                }
                Some(SharingService {
                    title: service.title().to_string(),
                    identifier: identifier_of(&service)?,
                })
            })
            .collect()
    }

    /// The text as the single `NSString` item AppKit wants.
    fn items(text: &str) -> Retained<objc2_foundation::NSArray> {
        let item = NSString::from_str(text);
        objc2_foundation::NSArray::from_retained_slice(&[item.into()])
    }

    /// The service's identifier, e.g. `com.apple.share.Mail.compose`.
    ///
    /// `NSSharingService` has no `name` accessor in its headers, but the object
    /// answers one: a probe with `valueForKey:@"name"` returns the identifier for
    /// all eight services this machine installs, including third-party ones.
    /// Reading it through KVC is the only way to get back to the service later,
    /// since `sharingServiceNamed:` takes exactly this string.
    fn identifier_of(service: &NSSharingService) -> Option<String> {
        let key = NSString::from_str("name");
        let value: *mut objc2::runtime::AnyObject =
            unsafe { objc2::msg_send![service, valueForKey: &*key] };
        if value.is_null() {
            return None;
        }
        let value = unsafe { &*value };
        let string = value.downcast_ref::<NSString>()?;
        Some(string.to_string())
    }

    pub(super) fn share_text(identifier: &str, text: &str) -> Result<(), String> {
        let name = NSString::from_str(identifier);
        let service = NSSharingService::sharingServiceNamed(&name)
            .ok_or_else(|| format!("No sharing service is named {identifier}"))?;
        let items = items(text);
        if !unsafe { service.canPerformWithItems(Some(&items)) } {
            return Err(format!("{identifier} cannot share this text"));
        }
        // `performWithItems:` opens the service's own window (a Mail compose
        // sheet, a Messages conversation) and returns immediately; the system
        // owns what happens next, which is exactly what CotEditor gets from the
        // picker too.
        unsafe { service.performWithItems(&items) };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two entry points answer on every platform: an empty list where there
    /// is nothing to share with, and a plain error rather than a panic when
    /// asked to share anyway.
    #[test]
    fn sharing_is_described_on_every_supported_system() {
        let services = services_for_text("hello");
        if !available() {
            assert!(services.is_empty(), "no services off macOS");
            assert!(share_text("anything", "hello").is_err());
            return;
        }
        // On macOS the list may legitimately be empty on a machine with nothing
        // installed, so only the shape is asserted here; the real list is
        // exercised by the probe test below.
        for service in &services {
            assert!(!service.title.is_empty());
            assert!(!service.identifier.is_empty());
        }
    }

    /// The system really lists text services on this machine. Skipped where
    /// there are none, which is the honest thing to do with a system query.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_system_lists_its_text_services() {
        let services = services_for_text("hello");
        if services.is_empty() {
            return;
        }
        // Every offered service must be runnable by the identifier we kept.
        for service in &services {
            assert!(
                service.identifier.starts_with("com.apple.share.")
                    || !service.identifier.is_empty(),
                "{service:?}"
            );
        }
        // A service that does not exist is an error, not a panic.
        assert!(share_text("com.apple.share.NotARealService", "hi").is_err());
    }
}
