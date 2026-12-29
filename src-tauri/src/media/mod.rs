//! Reads media files for the library. Originals are never copied or modified.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use base64::prelude::{Engine as _, BASE64_STANDARD};

use crate::core::modes::MediaKind;
use crate::db::NewWallpaper;
use crate::engine::EngineHandle;
use crate::error::{Error, Result};
use crate::platform::{imaging, shell};

pub const IMAGE_EXTENSIONS: &[&str] =
    &["jpg", "jpeg", "png", "bmp", "webp", "tif", "tiff", "gif", "heic", "avif"];
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "webm", "mov"];
const THUMBNAIL_SIZE: u32 = 640;

pub fn kind_of(path: &Path) -> Option<MediaKind> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        Some(MediaKind::Image)
    } else if VIDEO_EXTENSIONS.contains(&ext.as_str()) {
        Some(MediaKind::Video)
    } else {
        None
    }
}

/// Replaces folders by the supported files directly inside them.
pub fn expand(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        if !p.is_dir() {
            out.push(p);
            continue;
        }
        match std::fs::read_dir(&p) {
            Ok(entries) => {
                let mut files: Vec<PathBuf> =
                    entries.flatten().map(|e| e.path()).filter(|f| f.is_file() && kind_of(f).is_some()).collect();
                files.sort();
                out.append(&mut files);
            }
            Err(e) => tracing::warn!("could not read folder {}: {e}", p.display()),
        }
    }
    out
}

/// Reads metadata and creates the thumbnail. Must run on a thread with COM initialised.
pub fn inspect(path: &Path, thumbnails: &Path, engine: &EngineHandle) -> Result<NewWallpaper> {
    let kind = kind_of(path).ok_or_else(|| Error::msg("This file type is not supported"))?;
    let meta = std::fs::metadata(path)?;
    std::fs::create_dir_all(thumbnails)?;
    let mut h = DefaultHasher::new();
    (path, meta.len(), meta.modified()?).hash(&mut h);
    let thumb = thumbnails.join(format!("{:016x}.jpg", h.finish()));

    let mut item = NewWallpaper {
        path: path.to_string_lossy().into_owned(),
        kind,
        file_name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        width: None,
        height: None,
        duration: None,
        file_size: meta.len() as i64,
        thumbnail: Some(thumb.to_string_lossy().into_owned()),
    };
    match kind {
        MediaKind::Image => {
            let (w, h) = imaging::thumbnail(path, &thumb, THUMBNAIL_SIZE)
                .map_err(|e| Error::msg(format!("The image could not be read ({e})")))?;
            (item.width, item.height) = (Some(w), Some(h));
        }
        MediaKind::Video => inspect_video(path, &thumb, engine, &mut item)?,
    }
    Ok(item)
}

fn inspect_video(
    path: &Path, thumb: &Path, engine: &EngineHandle, item: &mut NewWallpaper,
) -> Result<()> {
    let info = shell::video_info(path).unwrap_or_else(|e| {
        tracing::warn!("no Shell metadata for {}: {e}", path.display());
        Default::default()
    });
    (item.width, item.height, item.duration) = (info.width, info.height, info.duration);
    let shell_thumb = shell::thumbnail(path, thumb, THUMBNAIL_SIZE);
    if item.width.is_some() && item.duration.is_some() && shell_thumb.is_ok() {
        return Ok(());
    }
    // Windows has no codec or handler for this file; WebView2 often does (WebM, for example).
    tracing::info!("reading {} through WebView2", path.display());
    let p = engine
        .probe(path.to_path_buf())
        .map_err(|e| Error::msg(format!("The video cannot be played ({e})")))?;
    (item.width, item.height) = (Some(p.width), Some(p.height));
    item.duration = p.duration.or(item.duration);
    if shell_thumb.is_err() {
        let jpeg = BASE64_STANDARD
            .decode(p.jpeg)
            .map_err(|_| Error::msg("The preview frame could not be read"))?;
        std::fs::write(thumb, jpeg)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kinds_ignoring_case() {
        assert_eq!(kind_of(Path::new("a.JPG")), Some(MediaKind::Image));
        assert_eq!(kind_of(Path::new("b.WebM")), Some(MediaKind::Video));
        assert_eq!(kind_of(Path::new("c.txt")), None);
        assert_eq!(kind_of(Path::new("noext")), None);
    }

    #[test]
    fn expands_folders_one_level() {
        let d = tempfile::tempdir().unwrap();
        for f in ["b.png", "a.mp4", "c.txt"] {
            std::fs::write(d.path().join(f), "x").unwrap();
        }
        std::fs::create_dir(d.path().join("sub.png")).unwrap();
        let single = PathBuf::from("single.xyz");
        let got = expand(vec![d.path().to_path_buf(), single.clone()]);
        assert_eq!(got.iter().filter(|p| p.is_file()).count(), 2);
        assert_eq!(got.last(), Some(&single));
    }
}
