//! File metadata and thumbnails from the Windows Shell.

use std::path::Path;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
use windows::Win32::Graphics::Gdi::{DeleteObject, HBITMAP};
use windows::Win32::UI::Shell::{
    ILFree, IShellItem2, IShellItemImageFactory, SHCreateItemFromParsingName, SHOpenFolderAndSelectItems,
    SHParseDisplayName, SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY,
};
use windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;

use crate::error::Result;

#[derive(Debug, Clone, Copy, Default)]
pub struct VideoInfo {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<f64>,
}

fn key(name: &str) -> windows::core::Result<PROPERTYKEY> {
    let mut k = PROPERTYKEY::default();
    unsafe { PSGetPropertyKeyFromName(&HSTRING::from(name), &mut k)? };
    Ok(k)
}

/// Fields stay `None` when Windows has no property handler or codec for the file.
pub fn video_info(path: &Path) -> Result<VideoInfo> {
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        let number = |name| item.GetUInt32(&key(name)?);
        let turned = number("System.Video.Orientation").is_ok_and(|o| o % 180 == 90);
        let mut width = number("System.Video.FrameWidth").ok().filter(|v| *v > 0);
        let mut height = number("System.Video.FrameHeight").ok().filter(|v| *v > 0);
        if turned {
            std::mem::swap(&mut width, &mut height);
        }
        let ticks = key("System.Media.Duration").and_then(|k| item.GetUInt64(&k)).ok();
        Ok(VideoInfo { width, height, duration: ticks.map(|t| t as f64 / 1e7).filter(|d| *d > 0.0) })
    }
}

/// Asks the Shell for a real thumbnail (never a file-type icon) and saves it as JPEG.
pub fn thumbnail(path: &Path, out: &Path, max: u32) -> Result<()> {
    struct Bitmap(HBITMAP);
    impl Drop for Bitmap {
        fn drop(&mut self) {
            if !unsafe { DeleteObject(self.0.into()) }.as_bool() {
                tracing::warn!("a thumbnail bitmap was not released");
            }
        }
    }
    unsafe {
        let f: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        let side = max as i32;
        let bmp = Bitmap(f.GetImage(
            SIZE { cx: side, cy: side }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK,
        )?);
        super::imaging::thumbnail_from_bitmap(bmp.0, out, max)
    }
}

/// Opens Explorer with the file selected.
pub fn reveal(path: &Path) -> Result<()> {
    unsafe {
        let mut pidl = std::ptr::null_mut();
        let name = HSTRING::from(path.as_os_str());
        SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut pidl, 0, None)?;
        let r = SHOpenFolderAndSelectItems(pidl, None, 0);
        ILFree(Some(pidl));
        Ok(r?)
    }
}
