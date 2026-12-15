// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::HashSet;

use ::windows::{
    Data::Xml::Dom::XmlDocument,
    UI::Notifications::{ToastNotification, ToastNotificationManager},
    core::HSTRING,
};
use aircoreclient::ChatId;
use uuid::Uuid;

use crate::notifications::{NotificationContent, NotificationHandle, NotificationId};

/// The AppUserModelID of the app.
///
/// Must match the installer's Start menu shortcut and the runner. Windows drops
/// toasts with an unregistered ID.
pub(super) const APP_ID: &str = "ms.air.Air";

/// Shows a toast and blocks until it is handed to Windows.
pub(super) fn show(notification: NotificationContent) -> ::windows::core::Result<()> {
    let NotificationContent {
        identifier,
        title,
        body,
        chat_id,
        ..
    } = notification;
    let chat = chat_id.uuid();
    let title = xml_escape(&title);
    let body = xml_escape(&body);

    // The header groups toasts per chat in the Notification Center.
    let header = if chat.is_nil() {
        String::new()
    } else {
        format!(r#"<header id="{chat}" title="{title}" arguments=""/>"#)
    };
    let xml = format!(
        r#"<toast>{header}<visual><binding template="ToastGeneric"><text>{title}</text><text>{body}</text></binding></visual></toast>"#
    );

    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    // Same tag and group replace the old toast in the history.
    toast.SetTag(&HSTRING::from(identifier.0.to_string()))?;
    if !chat.is_nil() {
        toast.SetGroup(&HSTRING::from(chat.to_string()))?;
    }
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
}

/// Lists the toasts of the app in the Notification Center.
pub(super) fn active() -> ::windows::core::Result<Vec<NotificationHandle>> {
    let history = ToastNotificationManager::History()?;
    let toasts = history.GetHistoryWithId(&APP_ID.into())?;
    let mut handles = Vec::new();
    for toast in toasts {
        let Ok(identifier) = Uuid::parse_str(&toast.Tag()?.to_string()) else {
            continue;
        };
        let chat_id = Uuid::parse_str(&toast.Group()?.to_string())
            .ok()
            .map(ChatId::new);
        handles.push(NotificationHandle {
            identifier: NotificationId(identifier),
            chat_id,
        });
    }
    Ok(handles)
}

/// Removes the toasts with the given identifiers from the history.
pub(super) fn cancel(identifiers: &[NotificationId]) -> ::windows::core::Result<()> {
    let identifiers: HashSet<Uuid> = identifiers.iter().map(|id| id.0).collect();
    let history = ToastNotificationManager::History()?;
    let app_id = HSTRING::from(APP_ID);
    for toast in history.GetHistoryWithId(&app_id)? {
        let tag = toast.Tag()?;
        let Ok(identifier) = Uuid::parse_str(&tag.to_string()) else {
            continue;
        };
        if identifiers.contains(&identifier) {
            // Removal needs the group, so it comes from the history entry.
            history.RemoveGroupedTagWithId(&tag, &toast.Group()?, &app_id)?;
        }
    }
    Ok(())
}

/// Escapes text for XML and drops characters invalid in XML 1.0.
fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if c >= '\u{20}' && c != '\u{FFFE}' && c != '\u{FFFF}' => out.push(c),
            _ => {}
        }
    }
    out
}
