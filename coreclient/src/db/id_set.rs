// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Binding a set of blob ids to a single query parameter.

use std::fmt::Write;

/// Encodes ids as a JSON array of hex strings.
///
/// A query matches a blob column against the set with
/// `col IN (SELECT unhex(value) FROM json_each(?))`. Binding one parameter
/// keeps the query checkable at compile time, unlike a placeholder per id.
pub(crate) fn json_id_set<T: AsRef<[u8]>>(ids: impl IntoIterator<Item = T>) -> String {
    let mut json = String::from("[");
    for (index, id) in ids.into_iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        json.push('"');
        for byte in id.as_ref() {
            write!(json, "{byte:02x}").expect("writing to a string never fails");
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
        assert_eq!(json_id_set::<&[u8]>([]), "[]");
        assert_eq!(
            json_id_set([[0x00, 0xab].as_slice(), &[0xff]]),
            r#"["00ab","ff"]"#
        );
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
        .bind(json_id_set(ids))
        .fetch_all(&pool)
        .await?;
        assert_eq!(found, [vec![1, 2, 3], vec![4, 5, 6]]);
        Ok(())
    }
}
