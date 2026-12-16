// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Contact links, `https://air.ms/u/#<username>`, and QR codes that hold them

use aircommon::identifiers::Username;
use anyhow::Result;
use flutter_rust_bridge::frb;
use url::Url;

use crate::api::{
    qr_code::{LumaFrame, QrScan, scan_qr_code},
    types::UiUsername,
};

const CONTACT_LINK_HOST: &str = "air.ms";
const CONTACT_LINK_PATH: &str = "/u/";

/// The link that opens a contact request to `username`.
#[frb(sync)]
pub fn contact_link(username: UiUsername) -> String {
    format!(
        "https://{CONTACT_LINK_HOST}{CONTACT_LINK_PATH}#{}",
        username.plaintext
    )
}

/// The username in a link made by [`contact_link`], or `None` for any other
/// URL.
#[frb(sync)]
pub fn parse_contact_link(url: String) -> Option<UiUsername> {
    let url = Url::parse(&url).ok()?;
    if url.scheme() != "https"
        || url.host_str() != Some(CONTACT_LINK_HOST)
        || url.path() != CONTACT_LINK_PATH
    {
        return None;
    }
    let username = Username::new(url.fragment()?.to_owned()).ok()?;
    Some(username.into())
}

/// A QR code that the contact scanner read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScannedContactCode {
    /// A contact link to this username.
    Link(UiUsername),
    /// A code without a contact link.
    Other,
}

/// Decodes the QR codes in a camera frame for the contact scanner.
///
/// Returns `None` if the frame holds no readable QR code. Fails if the
/// dimensions of the frame do not match its buffer.
pub fn decode_contact_qr_code(frame: LumaFrame) -> Result<Option<ScannedContactCode>> {
    let scan = scan_qr_code(&frame, |text| parse_contact_link(text.to_owned()))?;
    Ok(match scan {
        QrScan::Accepted(username) => Some(ScannedContactCode::Link(username)),
        QrScan::Rejected => Some(ScannedContactCode::Other),
        QrScan::Empty => None,
    })
}

#[cfg(test)]
mod tests {
    use quickcheck::{Arbitrary, Gen};
    use quickcheck_macros::quickcheck;

    use super::*;
    use crate::api::qr_code::tests::{blank_frame, render_code};

    fn username(plaintext: &str) -> UiUsername {
        UiUsername {
            plaintext: plaintext.to_owned(),
        }
    }

    fn parse(url: &str) -> Option<UiUsername> {
        parse_contact_link(url.to_owned())
    }

    #[test]
    fn builds_link() {
        assert_eq!(contact_link(username("alice")), "https://air.ms/u/#alice");
    }

    #[test]
    fn reads_link() {
        assert_eq!(parse("https://air.ms/u/#alice"), Some(username("alice")));
    }

    #[test]
    fn ignores_query() {
        assert_eq!(
            parse("https://air.ms/u/?utm_source=chat#alice"),
            Some(username("alice"))
        );
    }

    #[test]
    fn rejects_other_urls() {
        let cases = [
            ("not a URL", "alice"),
            ("http", "http://air.ms/u/#alice"),
            ("custom scheme", "air://air.ms/u/#alice"),
            ("another host", "https://example.com/u/#alice"),
            ("www subdomain", "https://www.air.ms/u/#alice"),
            ("root", "https://air.ms"),
            ("root with fragment", "https://air.ms/#alice"),
            ("other path", "https://air.ms/c/#alice"),
            ("no trailing slash", "https://air.ms/u#alice"),
            ("longer path", "https://air.ms/u/alice#alice"),
            ("no fragment", "https://air.ms/u/"),
            ("empty fragment", "https://air.ms/u/#"),
            ("uppercase", "https://air.ms/u/#Alice"),
            ("too short", "https://air.ms/u/#alic"),
            ("consecutive dashes", "https://air.ms/u/#al--ice"),
            ("leading digit", "https://air.ms/u/#1alice"),
            ("percent-encoded", "https://air.ms/u/#%61lice"),
        ];
        for (name, url) in cases {
            assert_eq!(parse(url), None, "{name}");
        }
    }

    #[test]
    fn scans_contact_link_code() {
        let frame = render_code("https://air.ms/u/#alice");
        assert_eq!(
            decode_contact_qr_code(frame).unwrap(),
            Some(ScannedContactCode::Link(username("alice")))
        );
    }

    #[test]
    fn scans_other_code() {
        let cases = [
            ("text", "hello world"),
            ("other link", "https://example.com/u/#alice"),
            ("invalid username", "https://air.ms/u/#Alice"),
        ];
        for (name, content) in cases {
            assert_eq!(
                decode_contact_qr_code(render_code(content)).unwrap(),
                Some(ScannedContactCode::Other),
                "{name}"
            );
        }
    }

    #[test]
    fn scans_nothing_without_code() {
        assert_eq!(decode_contact_qr_code(blank_frame()).unwrap(), None);
    }

    /// A username that passes `Username::new`.
    #[derive(Debug, Clone)]
    struct ValidUsername(UiUsername);

    impl Arbitrary for ValidUsername {
        fn arbitrary(g: &mut Gen) -> Self {
            const ANY: &[u8] = b"-0123456789abcdefghijklmnopqrstuvwxyz";
            const NO_DIGIT: &[u8] = b"-abcdefghijklmnopqrstuvwxyz";
            const NO_DASH: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
            // Between the 5 and 63 bytes `Username::new` accepts
            let len = 5 + usize::arbitrary(g) % 59;
            let mut plaintext = String::with_capacity(len);
            while plaintext.len() < len {
                let charset = match plaintext.as_bytes().last() {
                    None => NO_DIGIT,
                    Some(b'-') => NO_DASH,
                    Some(_) => ANY,
                };
                plaintext.push(char::from(*g.choose(charset).unwrap()));
            }
            Self(UiUsername { plaintext })
        }
    }

    #[quickcheck]
    fn link_round_trips(ValidUsername(username): ValidUsername) -> bool {
        assert!(username.validation_error().is_none(), "{username:?}");
        parse_contact_link(contact_link(username.clone())) == Some(username)
    }
}
