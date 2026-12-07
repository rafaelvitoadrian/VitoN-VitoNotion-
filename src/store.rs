use std::{path::Path, time::Duration};

use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, TransactionBehavior, params};

use crate::model::Workspace;

pub(crate) const MAX_WORKSPACE_BYTES: usize = 64 * 1024 * 1024;

const APPLICATION_ID: i64 = 0x564E_4F54;
const SCHEMA_VERSION: i64 = 1;

/// The workspace revision makes a save conditional on the version last loaded.
pub(crate) trait WorkspaceStore {
    fn load(&self) -> Result<(Workspace, i64)>;
    fn save(&self, workspace: &Workspace, expected: i64) -> Result<i64>;
}

pub(crate) struct SqliteStore {
    connection: Connection,
}

impl SqliteStore {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let mut connection = Connection::open(path).with_context(|| {
            format!("Basis data ruang kerja gagal dibuka di {}", path.display())
        })?;
        connection.busy_timeout(Duration::from_secs(2))?;
        connection.pragma_update(None, "synchronous", "FULL")?;

        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let application_id: i64 =
            transaction.pragma_query_value(None, "application_id", |row| row.get(0))?;
        let version: i64 =
            transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;

        if application_id == 0 && version == 0 {
            let entries: i64 = transaction.query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*'",
                [],
                |row| row.get(0),
            )?;
            ensure!(entries == 0, "Berkas berisi basis data SQLite lain");
            transaction.execute_batch(
                "CREATE TABLE workspace (
                    id INTEGER PRIMARY KEY CHECK (id = 1),
                    revision INTEGER NOT NULL CHECK (revision >= 0),
                    payload BLOB NOT NULL
                ) STRICT;",
            )?;
            let payload = encode_workspace(&Workspace::default())?;
            transaction.execute(
                "INSERT INTO workspace (id, revision, payload) VALUES (1, 0, ?1)",
                [payload],
            )?;
            transaction.pragma_update(None, "application_id", APPLICATION_ID)?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        } else {
            ensure!(
                application_id == APPLICATION_ID,
                "Berkas ini milik aplikasi lain"
            );
            ensure!(
                version == SCHEMA_VERSION,
                "Skema basis data ruang kerja {version} belum didukung"
            );
        }

        transaction.commit()?;
        Ok(Self { connection })
    }
}

impl WorkspaceStore for SqliteStore {
    fn load(&self) -> Result<(Workspace, i64)> {
        let (revision, payload): (i64, Option<Vec<u8>>) = self
            .connection
            .query_row(
                "SELECT revision, CASE WHEN length(payload) <= ?1 THEN payload END
                 FROM workspace WHERE id = 1",
                [MAX_WORKSPACE_BYTES as i64],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .context("Ruang kerja tersimpan gagal dibaca")?;
        let payload = payload.context("Ruang kerja tersimpan melebihi batas 64 MiB")?;
        let workspace: Workspace =
            serde_json::from_slice(&payload).context("Ruang kerja tersimpan tidak valid")?;
        workspace
            .validate()
            .context("Ruang kerja tersimpan tidak valid")?;
        Ok((workspace, revision))
    }

    fn save(&self, workspace: &Workspace, expected: i64) -> Result<i64> {
        let revision = expected
            .checked_add(1)
            .context("Nomor revisi ruang kerja melebihi batas")?;
        let payload = encode_workspace(workspace)?;
        let changes = self
            .connection
            .execute(
                "UPDATE workspace SET revision = ?1, payload = ?2 WHERE id = 1 AND revision = ?3",
                params![revision, payload, expected],
            )
            .context("Ruang kerja gagal disimpan")?;
        ensure!(
            changes == 1,
            "Ruang kerja diubah di jendela lain. Ekspor perubahan Anda ke ZIP sebelum membuka ulang"
        );
        Ok(revision)
    }
}

fn encode_workspace(workspace: &Workspace) -> Result<Vec<u8>> {
    workspace.validate()?;
    let payload = serde_json::to_vec(workspace).context("Ruang kerja gagal dikodekan")?;
    ensure!(
        payload.len() <= MAX_WORKSPACE_BYTES,
        "Ruang kerja melebihi batas 64 MiB"
    );
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_across_reopens_and_rejects_a_stale_writer() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("workspace.sqlite3");
        let first = SqliteStore::open(&path)?;
        let second = SqliteStore::open(&path)?;
        let (mut workspace, revision) = first.load()?;
        let (stale_workspace, stale_revision) = second.load()?;
        assert_eq!(revision, 0);
        workspace
            .pages
            .push(crate::model::Page::new("Catatan pertama"));
        assert_eq!(first.save(&workspace, revision)?, 1);
        let error = second.save(&stale_workspace, stale_revision).unwrap_err();
        assert!(error.to_string().contains("jendela lain"));

        drop(first);
        drop(second);
        let reopened = SqliteStore::open(&path)?;
        let (saved, revision) = reopened.load()?;
        assert_eq!(revision, 1);
        assert_eq!(
            serde_json::to_value(&saved)?,
            serde_json::to_value(&workspace)?
        );
        Ok(())
    }

    #[test]
    fn refuses_to_initialize_an_unrelated_sqlite_file() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("unrelated.sqlite3");
        let unrelated = Connection::open(&path)?;
        unrelated.execute_batch("CREATE TABLE private_data (content TEXT NOT NULL);")?;

        assert!(SqliteStore::open(&path).is_err());
        let version: i64 = unrelated.pragma_query_value(None, "user_version", |row| row.get(0))?;
        assert_eq!(version, 0);
        Ok(())
    }
}
