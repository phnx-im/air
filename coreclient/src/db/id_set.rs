// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Binding a set of blob ids to a single query parameter.
//!
//! A set is a JSON array of hex strings. A query matches a blob column against
//! it with `col IN (SELECT unhex(value) FROM json_each(?))`. Binding one
//! parameter keeps the query checkable at compile time, unlike a placeholder
//! per id.

use aircommon::identifiers::MimiId;

use crate::{ChatId, MessageId};

pub(crate) fn chat_id_set(ids: &[ChatId]) -> String {
    hex_id_set(ids.iter().map(|id| id.uuid.as_bytes()))
}

pub(crate) fn message_id_set<'a>(ids: impl Iterator<Item = &'a MessageId>) -> String {
    hex_id_set(ids.map(|id| id.uuid.as_bytes()))
}

pub(crate) fn mimi_id_set<'a>(ids: impl Iterator<Item = &'a MimiId>) -> String {
    hex_id_set(ids.map(|id| id.as_bytes()))
}

/// Encodes ids of `N` bytes as a JSON array of hex strings.
///
/// With a fixed width, the iterator's size hint gives the whole length, so
/// the string is allocated once.
fn hex_id_set<'a, const N: usize>(ids: impl Iterator<Item = &'a [u8; N]>) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let (lower, upper) = ids.size_hint();
    let mut json = String::with_capacity(2 + upper.unwrap_or(lower) * (2 * N + 3));
    json.push('[');
    for (index, id) in ids.enumerate() {
        if index > 0 {
            json.push(',');
        }
        json.push('"');
        for byte in id {
            json.push(HEX[usize::from(byte >> 4)] as char);
            json.push(HEX[usize::from(byte & 0xf)] as char);
        }
        json.push('"');
    }
    json.push(']');
    json
}

#[cfg(test)]
mod tests {
    use sqlx::{SqlitePool, query_scalar};

    use super::*;

    #[test]
    fn encodes_hex_strings() {
        assert_eq!(hex_id_set(std::iter::empty::<&[u8; 2]>()), "[]");

        let json = hex_id_set([[0x00, 0xab], [0xff, 0x10]].iter());
        assert_eq!(json, r#"["00ab","ff10"]"#);
        assert_eq!(json.capacity(), json.len());
    }

    #[sqlx::test]
    async fn matches_blobs(pool: SqlitePool) -> anyhow::Result<()> {
        let ids = [[1u8, 2, 3], [4, 5, 6]];
        let found: Vec<Vec<u8>> = query_scalar(
            "WITH blobs(id) AS (VALUES (x'010203'), (x'070809'), (x'040506'))
            SELECT id FROM blobs
            WHERE id IN (SELECT unhex(value) FROM json_each(?))
            ORDER BY id",
        )
        .bind(hex_id_set(ids.iter()))
        .fetch_all(&pool)
        .await?;
        assert_eq!(found, [vec![1, 2, 3], vec![4, 5, 6]]);
        Ok(())
    }
}
