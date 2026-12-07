use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{model::Workspace, store::MAX_WORKSPACE_BYTES};

const FORMAT_VERSION: u32 = 1;
const MEMBER_NAME: &str = "workspace.json";
// Room for the JSON envelope, Zip headers, and Deflate overhead for large backups.
const MAX_MEMBER_BYTES: usize = MAX_WORKSPACE_BYTES + 1024;
const MAX_ARCHIVE_BYTES: u64 = (MAX_MEMBER_BYTES + 1024 * 1024) as u64;

#[derive(Serialize)]
struct BackupRef<'a> {
    format_version: u32,
    workspace: &'a Workspace,
}

#[derive(Deserialize)]
struct Backup {
    format_version: u32,
    workspace: Workspace,
}

pub(crate) fn export(path: &Path, workspace: &Workspace) -> Result<()> {
    workspace.validate()?;
    let backup = BackupRef {
        format_version: FORMAT_VERSION,
        workspace,
    };
    let payload = serde_json::to_vec(&backup).context("Cadangan gagal dikodekan")?;
    ensure!(
        payload.len() <= MAX_MEMBER_BYTES,
        "Ruang kerja melebihi batas ukuran cadangan"
    );

    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(directory)
        .context("Berkas cadangan sementara gagal dibuat")?;
    let mut writer = ZipWriter::new(temporary.as_file_mut());
    writer.start_file(
        MEMBER_NAME,
        SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
    )?;
    writer.write_all(&payload)?;
    writer.finish()?.sync_all()?;
    temporary.persist_noclobber(path).with_context(|| {
        format!(
            "Cadangan gagal disimpan di {}. Gunakan nama berkas baru",
            path.display()
        )
    })?;
    Ok(())
}

pub(crate) fn import(path: &Path) -> Result<Workspace> {
    let mut file = File::open(path).context("Cadangan ZIP gagal dibuka")?;
    let metadata = file.metadata()?;
    ensure!(metadata.is_file(), "Cadangan harus berupa berkas biasa");
    ensure!(
        metadata.len() <= MAX_ARCHIVE_BYTES,
        "Cadangan ZIP terlalu besar"
    );

    check_zip_directory(&mut file)?;

    let mut archive = ZipArchive::new(file).context("Arsip ZIP cadangan tidak valid")?;
    ensure!(
        archive.len() == 1,
        "Arsip cadangan harus berisi satu berkas workspace.json"
    );
    let member = archive
        .by_index(0)
        .context("workspace.json di dalam arsip gagal dibuka")?;
    ensure!(
        member.is_file() && !member.is_symlink() && member.name_raw() == MEMBER_NAME.as_bytes(),
        "workspace.json harus berupa berkas biasa"
    );
    let expected_length = member.size();
    ensure!(
        expected_length <= MAX_MEMBER_BYTES as u64,
        "Data cadangan terlalu besar"
    );

    let mut payload = Vec::new();
    member
        .take(MAX_MEMBER_BYTES as u64 + 1)
        .read_to_end(&mut payload)
        .context("Data cadangan gagal dibaca atau checksum ZIP tidak cocok")?;
    ensure!(
        payload.len() as u64 == expected_length,
        "Ukuran data cadangan berbeda dari informasi di arsip"
    );

    // Check the envelope before decoding the workspace, which can differ by format version.
    #[derive(Deserialize)]
    struct Version {
        format_version: u32,
    }

    let version: Version =
        serde_json::from_slice(&payload).context("Versi format cadangan tidak valid")?;
    ensure!(
        version.format_version == FORMAT_VERSION,
        "Format cadangan {} belum didukung",
        version.format_version
    );

    let Backup {
        format_version,
        workspace,
    } = serde_json::from_slice(&payload).context("Isi ruang kerja dalam cadangan tidak valid")?;
    ensure!(
        format_version == FORMAT_VERSION,
        "Format cadangan belum didukung"
    );
    workspace
        .validate()
        .context("Isi ruang kerja dalam cadangan tidak valid")?;
    Ok(workspace)
}

fn check_zip_directory(file: &mut File) -> Result<()> {
    // Our writer uses a classic, single-disk ZIP without an archive comment.
    // Check the original entry count before ZipArchive coalesces duplicate paths.
    let mut footer = [0_u8; 22];
    file.seek(SeekFrom::End(-(footer.len() as i64)))
        .context("Arsip ZIP cadangan tidak valid")?;
    file.read_exact(&mut footer)?;
    ensure!(
        footer[..12] == [0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 1, 0, 1, 0]
            && footer[20..22] == [0, 0],
        "Arsip cadangan harus berisi satu berkas workspace.json"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_round_trip_preserves_workspace_and_refuses_overwrite() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("backup.zip");
        let mut original = Workspace::default();
        let mut page = crate::model::Page::new("Cadangan 1 • Rencana");
        page.blocks.push(crate::model::Block::new(
            crate::model::BlockKind::Todo,
            "Buka kembali cadangan",
        ));
        original.pages.push(page);
        export(&path, &original)?;
        let restored = import(&path)?;
        assert_eq!(
            serde_json::to_value(&restored)?,
            serde_json::to_value(&original)?
        );
        assert!(export(&path, &original).is_err());
        assert_eq!(
            serde_json::to_value(import(&path)?)?,
            serde_json::to_value(&original)?
        );
        Ok(())
    }

    #[test]
    fn rejects_unexpected_members_without_extracting_anything() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("backup.zip");
        let mut archive = ZipWriter::new(File::create(&path)?);
        archive.start_file("../workspace.json", SimpleFileOptions::default())?;
        archive.write_all(b"{}")?;
        archive.finish()?;

        assert!(import(&path).is_err());
        assert_eq!(directory.path().read_dir()?.count(), 1);
        Ok(())
    }

    #[test]
    fn rejects_archives_with_multiple_members() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("backup.zip");
        let mut archive = ZipWriter::new(File::create(&path)?);
        archive.start_file(MEMBER_NAME, SimpleFileOptions::default())?;
        archive.write_all(br#"{"format_version":1,"workspace":{"pages":[]}}"#)?;
        archive.start_file("another.json", SimpleFileOptions::default())?;
        archive.write_all(b"{}")?;
        archive.finish()?;

        assert!(import(&path).is_err());
        Ok(())
    }

    #[test]
    fn rejects_unknown_backup_format_before_deserializing_workspace() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("backup.zip");
        let mut archive = ZipWriter::new(File::create(&path)?);
        archive.start_file(MEMBER_NAME, SimpleFileOptions::default())?;
        archive.write_all(br#"{"format_version":255,"workspace":null}"#)?;
        archive.finish()?;

        let failure = import(&path)
            .err()
            .context("unexpectedly imported unknown format")?;
        assert!(
            failure
                .to_string()
                .contains("Format cadangan 255 belum didukung")
        );
        Ok(())
    }
}
