// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use anyhow::{Context, Result};
use askama::Template;
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use semver::Version;
use serde::Deserialize;

pub(crate) const EXPIRATIONS_FILE: &str = "server/configuration/version_expirations.yaml";

/// Render context for `templates/version_expirations.yaml.jinja`.
#[derive(Template)]
#[template(path = "version_expirations.yaml.jinja", escape = "none")]
struct ExpirationsTemplate {
    entries: Vec<TemplateEntry>,
}

struct TemplateEntry {
    older_than: String,
    expires_on: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Entry {
    older_than: Version,
    #[serde(deserialize_with = "date_or_datetime")]
    expires_on: DateTime<Utc>,
}

/// Accepts a date `YYYY-MM-DD` (midnight UTC) or an RFC 3339 timestamp.
///
/// Mirrors the deserializer in `airbackend::settings`.
fn date_or_datetime<'de, D>(d: D) -> Result<DateTime<Utc>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let s: String = serde::Deserialize::deserialize(d)?;
    if let Ok(date) = s.parse::<NaiveDate>() {
        return Ok(date.and_time(NaiveTime::MIN).and_utc());
    }
    DateTime::parse_from_rfc3339(&s)
        .map(|dt| dt.to_utc())
        .map_err(serde::de::Error::custom)
}

#[derive(Deserialize)]
struct ConfigFile {
    application: Application,
}

#[derive(Deserialize)]
struct Application {
    #[serde(default)]
    version_expirations: Vec<Entry>,
}

/// Outcome of [`schedule_expiry`].
#[derive(Debug, PartialEq)]
pub(crate) enum Scheduled {
    /// The file already has an entry for the version, which expires at this
    /// date and stays as it is.
    Existing(DateTime<Utc>),
    /// The contents of the file with the new entry.
    Added(String),
}

/// Schedules all client versions below `older_than` to expire at
/// `expires_on`, given the contents of the expirations file.
///
/// An existing entry for `older_than` is kept as it is. This keeps hand edits
/// and makes publishing a patch release of the same line a no-op.
pub(crate) fn schedule_expiry(
    contents: &str,
    older_than: &Version,
    expires_on: DateTime<Utc>,
) -> Result<Scheduled> {
    let mut entries = parse_entries(contents)?;
    if let Some(entry) = entries.iter().find(|entry| &entry.older_than == older_than) {
        return Ok(Scheduled::Existing(entry.expires_on));
    }
    entries.push(Entry {
        older_than: older_than.clone(),
        expires_on,
    });
    entries.sort_unstable_by(|a, b| a.older_than.cmp(&b.older_than));
    Ok(Scheduled::Added(render_entries(&entries)?))
}

fn parse_entries(contents: &str) -> Result<Vec<Entry>> {
    let file: ConfigFile = config::Config::builder()
        .add_source(config::File::from_str(contents, config::FileFormat::Yaml))
        .build()
        .and_then(config::Config::try_deserialize)
        .with_context(|| format!("failed to parse {EXPIRATIONS_FILE}"))?;
    Ok(file.application.version_expirations)
}

fn render_entries(entries: &[Entry]) -> Result<String> {
    let template = ExpirationsTemplate {
        entries: entries
            .iter()
            .map(|entry| TemplateEntry {
                older_than: entry.older_than.to_string(),
                // date-only: a hand-edited timestamp is truncated to midnight
                // UTC of its day, which only ever tightens an expiry
                expires_on: entry.expires_on.format("%Y-%m-%d").to_string(),
            })
            .collect(),
    };
    // askama drops the template's trailing newline
    let mut out = template.render()?;
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use crate::util::workspace_root;

    use super::*;

    fn version(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    fn time(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    fn header() -> &'static str {
        let template = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/templates/version_expirations.yaml.jinja"
        ));
        template.split_once("application:").unwrap().0
    }

    fn file(entries: &[(&str, &str)]) -> String {
        let mut contents = format!("{}application:\n  version_expirations:", header());
        if entries.is_empty() {
            contents.push_str(" []");
        }
        contents.push('\n');
        for (older_than, expires_on) in entries {
            contents.push_str(&format!(
                "    - older_than: \"{older_than}\"\n      expires_on: \"{expires_on}\"\n"
            ));
        }
        contents
    }

    #[test]
    fn adds_entry_to_empty_list() {
        let scheduled =
            schedule_expiry(&file(&[]), &version("0.20.0"), time("2026-09-02T00:00:00Z")).unwrap();
        assert_eq!(
            scheduled,
            Scheduled::Added(file(&[("0.20.0", "2026-09-02")]))
        );
    }

    #[test]
    fn existing_entry_is_kept() {
        let contents = file(&[("0.20.0", "2026-09-02")]);
        for expires_on in ["2026-08-30T00:00:00Z", "2026-09-10T00:00:00Z"] {
            let scheduled =
                schedule_expiry(&contents, &version("0.20.0"), time(expires_on)).unwrap();
            assert_eq!(scheduled, Scheduled::Existing(time("2026-09-02T00:00:00Z")));
        }
    }

    #[test]
    fn existing_timestamp_is_reported_as_is() {
        let contents = file(&[("0.20.0", "2026-09-02T15:30:00Z")]);
        let scheduled =
            schedule_expiry(&contents, &version("0.20.0"), time("2026-09-10T00:00:00Z")).unwrap();
        assert_eq!(scheduled, Scheduled::Existing(time("2026-09-02T15:30:00Z")));
    }

    #[test]
    fn entries_are_sorted_by_version() {
        let contents = file(&[("0.19.0", "2026-08-01"), ("0.21.0", "2026-09-20")]);
        let scheduled =
            schedule_expiry(&contents, &version("0.20.0"), time("2026-09-02T00:00:00Z")).unwrap();
        let expected = file(&[
            ("0.19.0", "2026-08-01"),
            ("0.20.0", "2026-09-02"),
            ("0.21.0", "2026-09-20"),
        ]);
        assert_eq!(scheduled, Scheduled::Added(expected));
    }

    #[test]
    fn invalid_file_is_an_error() {
        let result = schedule_expiry(
            "application:\n  version_expirations:\n    - older_than: \"x\"\n",
            &version("0.20.0"),
            time("2026-09-02T00:00:00Z"),
        );
        assert!(result.is_err());
    }

    #[test]
    fn committed_file_matches_the_template() {
        let path = workspace_root().join(EXPIRATIONS_FILE);
        let contents = std::fs::read_to_string(&path).unwrap();
        let entries = parse_entries(&contents).unwrap();
        assert_eq!(render_entries(&entries).unwrap(), contents);
    }
}
