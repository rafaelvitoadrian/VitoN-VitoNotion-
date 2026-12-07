use std::{
    collections::HashSet,
    fmt,
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageFormat, ImageReader, Limits};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use uuid::Uuid;

const MAX_IMAGE: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Workspace {
    pub pages: Vec<Page>,
}

impl Workspace {
    pub fn validate(&self) -> Result<()> {
        let mut ids = HashSet::new();
        for page in &self.pages {
            ensure!(
                !page.id.is_nil() && ids.insert(page.id),
                "ID halaman kosong atau ganda"
            );
            for block in &page.blocks {
                ensure!(
                    !block.id.is_nil() && ids.insert(block.id),
                    "ID blok kosong atau ganda"
                );
                ensure!(
                    block.kind == BlockKind::Image || block.image.is_none(),
                    "Lampiran gambar pada tipe blok yang tidak sesuai"
                );
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Page {
    pub id: Uuid,
    pub title: String,
    pub cover: Option<Picture>,
    pub blocks: Vec<Block>,
}

impl Page {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            cover: None,
            blocks: Vec::new(),
        }
    }

    pub fn name(&self) -> &str {
        if self.title.trim().is_empty() {
            "Tanpa judul"
        } else {
            self.title.trim()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Block {
    pub id: Uuid,
    pub kind: BlockKind,
    pub text: String,
    pub checked: bool,
    pub image: Option<Picture>,
}

impl Block {
    pub fn new(kind: BlockKind, text: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind,
            text: text.into(),
            checked: false,
            image: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BlockKind {
    Text,
    Heading1,
    Heading2,
    Heading3,
    Bullet,
    Numbered,
    Todo,
    Toggle,
    Link,
    Quote,
    Callout,
    Code,
    Image,
    Divider,
}

impl BlockKind {
    pub const ALL: [Self; 14] = [
        Self::Text,
        Self::Heading1,
        Self::Heading2,
        Self::Heading3,
        Self::Bullet,
        Self::Numbered,
        Self::Todo,
        Self::Toggle,
        Self::Link,
        Self::Quote,
        Self::Callout,
        Self::Code,
        Self::Image,
        Self::Divider,
    ];
}

impl fmt::Display for BlockKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text => "Teks",
            Self::Heading1 => "Judul 1",
            Self::Heading2 => "Judul 2",
            Self::Heading3 => "Judul 3",
            Self::Bullet => "Poin",
            Self::Numbered => "Daftar bernomor",
            Self::Toggle => "Teks lipat",
            Self::Link => "Tautan",
            Self::Todo => "Daftar tugas",
            Self::Quote => "Kutipan",
            Self::Callout => "Sorotan",
            Self::Code => "Kode",
            Self::Image => "Gambar",
            Self::Divider => "Pemisah",
        })
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Picture(Vec<u8>);

impl Picture {
    pub fn read(path: &Path) -> Result<Self> {
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_IMAGE as u64 + 1)
            .read_to_end(&mut bytes)?;
        let picture = Self(bytes);
        picture.decode()?;
        Ok(picture)
    }

    pub fn decode(&self) -> Result<image::RgbaImage> {
        ensure!(self.0.len() <= MAX_IMAGE, "Ukuran gambar melebihi 8 MiB");
        let format = image::guess_format(&self.0).context("Berkas gambar tidak dikenali")?;
        ensure!(
            matches!(format, ImageFormat::Png | ImageFormat::Jpeg),
            "Pilih gambar PNG atau JPEG"
        );
        let mut reader = ImageReader::with_format(Cursor::new(self.0.as_slice()), format);
        let mut limits = Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(80 * 1024 * 1024);
        reader.limits(limits);
        Ok(reader
            .decode()
            .context("Gambar rusak atau dimensinya melebihi 4096 piksel")?
            .into_rgba8())
    }
}

impl Serialize for Picture {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Picture {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let encoded = String::deserialize(deserializer)?;
        if encoded.len() > MAX_IMAGE.div_ceil(3) * 4 {
            return Err(D::Error::custom("Lampiran melebihi 8 MiB"));
        }
        let picture = Self(STANDARD.decode(encoded).map_err(D::Error::custom)?);
        picture.decode().map_err(D::Error::custom)?;
        Ok(picture)
    }
}
