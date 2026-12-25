//! Optional photo index of the inscription photo collection (`photos.json`).
//!
//! The command line tool prints credits and links only; it never reads the pictures.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::loader::resolve_data_dir;
use super::{Cli, CliError};

/// File name looked for in the data directory.
pub const PHOTO_INDEX_FILE: &str = "inscription-photos.json";
const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhotoKind {
    Photo,
    Drawing,
    Copy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Photo {
    /// File in the collection, or `None` when the picture is only at `remote_url`.
    pub file: Option<String>,
    #[serde(default)]
    pub remote_url: Option<String>,
    pub kind: PhotoKind,
    pub creator: Option<String>,
    pub institution: Option<String>,
    pub licence: String,
    pub licence_url: String,
    pub source_name: String,
    pub source_url: String,
    #[serde(default)]
    pub also_shows: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhotoEntry {
    pub photos: Vec<Photo>,
    pub link: Option<PhotoLink>,
}

#[derive(Debug, Deserialize)]
pub struct PhotoIndex {
    format_version: u32,
    inscriptions: BTreeMap<String, PhotoEntry>,
}

impl PhotoIndex {
    fn read(path: &Path) -> Result<Self, CliError> {
        let bad = |why: String| {
            CliError::data(format!(
                "cannot use photo index '{}': {why}",
                path.display()
            ))
        };
        let bytes = fs::read(path).map_err(|err| bad(err.to_string()))?;
        let index: Self = serde_json::from_slice(&bytes).map_err(|err| bad(err.to_string()))?;
        if index.format_version != FORMAT_VERSION {
            return Err(bad(format!(
                "format version {} is not supported",
                index.format_version
            )));
        }
        Ok(index)
    }

    pub fn get(&self, inscription_id: &str) -> Option<&PhotoEntry> {
        self.inscriptions.get(inscription_id)
    }
}

/// Read `--photos FILE`, or the index in the data directory when there is one.
pub fn load_photo_index(cli: &Cli, file: Option<&Path>) -> Result<Option<PhotoIndex>, CliError> {
    if let Some(path) = file {
        return PhotoIndex::read(path).map(Some);
    }
    if !cli.pack.is_empty() {
        return Ok(None);
    }
    let path = resolve_data_dir(cli)?.0.join(PHOTO_INDEX_FILE);
    if path.is_file() {
        PhotoIndex::read(&path).map(Some)
    } else {
        Ok(None)
    }
}

/// Lines such as `Photo: A. Photographer, Nationalmuseet (CC BY-SA 4.0) https://...`.
pub fn photo_lines(entry: &PhotoEntry) -> Vec<String> {
    if entry.photos.is_empty() {
        return entry
            .link
            .iter()
            .map(|link| {
                format!(
                    "Photos: none openly licensed; see {}: {}",
                    link.label, link.url
                )
            })
            .collect();
    }
    entry
        .photos
        .iter()
        .map(|photo| {
            let label = match photo.kind {
                PhotoKind::Photo => "Photo",
                PhotoKind::Drawing => "Drawing",
                PhotoKind::Copy => "Photo of a modern copy",
            };
            let names: Vec<&str> = [photo.creator.as_deref(), photo.institution.as_deref()]
                .into_iter()
                .flatten()
                .collect();
            let credit = if names.is_empty() {
                photo.source_name.clone()
            } else {
                names.join(", ")
            };
            let also = if photo.also_shows.is_empty() {
                String::new()
            } else {
                format!(" [also shows {}]", photo.also_shows.join(", "))
            };
            format!(
                "{label}: {credit} ({}){also} {}",
                photo.licence, photo.source_url
            )
        })
        .collect()
}
