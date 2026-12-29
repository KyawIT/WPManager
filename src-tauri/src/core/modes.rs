//! Turns "which wallpaper goes where" into concrete work for the image and video engines.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::fit::FitMode;
use super::geometry::{virtual_bounds, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperMode {
    #[default]
    Sync,
    Independent,
    Span,
}

impl WallpaperMode {
    pub const ALL: [WallpaperMode; 3] = [Self::Sync, Self::Independent, Self::Span];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sync => "sync",
            Self::Independent => "independent",
            Self::Span => "span",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.as_str() == s)
    }
}

/// Monitor id used for assignments that apply to every display (sync and span).
pub const ALL_MONITORS: &str = "*";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub wallpaper_id: i64,
    pub fit: FitMode,
}

/// Assignments of one mode, keyed by monitor id (or [`ALL_MONITORS`]).
pub type Assignments = HashMap<String, Assignment>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Image,
    Video,
}

#[derive(Debug, Clone)]
pub struct PlanMonitor {
    pub id: String,
    pub rect: Rect,
    pub primary: bool,
}

#[derive(Debug, Clone)]
pub struct PlanMedia {
    pub path: PathBuf,
    pub kind: MediaKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageTarget {
    pub monitor_id: String,
    pub rect: Rect,
    pub path: PathBuf,
    pub fit: FitMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface {
    /// Monitor id, or [`ALL_MONITORS`] for a spanning surface.
    pub key: String,
    pub rect: Rect,
    /// Monitors this surface covers; used to decide when it is hidden.
    pub monitors: Vec<Rect>,
    pub path: PathBuf,
    pub fit: FitMode,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// One image per monitor (sync and independent).
    pub images: Vec<ImageTarget>,
    /// One image over the whole virtual desktop.
    pub span_image: Option<(PathBuf, FitMode)>,
    pub surfaces: Vec<Surface>,
}

pub fn build_plan(
    mode: WallpaperMode,
    assignments: &Assignments,
    monitors: &[PlanMonitor],
    media: impl Fn(i64) -> Option<PlanMedia>,
) -> Plan {
    let mut plan = Plan::default();
    if mode == WallpaperMode::Span {
        let rects: Vec<Rect> = monitors.iter().map(|m| m.rect).collect();
        let target = assignments
            .get(ALL_MONITORS)
            .and_then(|a| Some((a.fit, media(a.wallpaper_id)?)));
        if let (Some(bounds), Some((fit, item))) = (virtual_bounds(&rects), target) {
            match item.kind {
                MediaKind::Image => plan.span_image = Some((item.path, fit)),
                MediaKind::Video => plan.surfaces.push(Surface {
                    key: ALL_MONITORS.into(),
                    rect: bounds,
                    monitors: rects,
                    path: item.path,
                    fit,
                }),
            }
        }
        return plan;
    }
    for m in monitors {
        let key = if mode == WallpaperMode::Sync { ALL_MONITORS } else { m.id.as_str() };
        let Some(a) = assignments.get(key) else { continue };
        let Some(item) = media(a.wallpaper_id) else { continue };
        match item.kind {
            MediaKind::Image => plan.images.push(ImageTarget {
                monitor_id: m.id.clone(),
                rect: m.rect,
                path: item.path,
                fit: a.fit,
            }),
            MediaKind::Video => plan.surfaces.push(Surface {
                key: m.id.clone(),
                rect: m.rect,
                monitors: vec![m.rect],
                path: item.path,
                fit: a.fit,
            }),
        }
    }
    plan
}

/// Assignments to store for `to` when the user switches modes.
///
/// Sync always follows what the primary monitor shows, so leaving Independent re-seeds it.
/// Otherwise a mode keeps its own earlier choice, and is only seeded when it has none.
pub fn seed_on_switch(
    from: WallpaperMode,
    current: &Assignments,
    to: WallpaperMode,
    existing: &Assignments,
    monitors: &[PlanMonitor],
) -> Assignments {
    let shown_on = |id: &str| match from {
        WallpaperMode::Independent => current.get(id),
        _ => current.get(ALL_MONITORS),
    };
    let from_primary = monitors.iter().find(|m| m.primary).and_then(|m| shown_on(&m.id));
    match to {
        WallpaperMode::Independent => {
            let mut out = existing.clone();
            for m in monitors {
                if let (false, Some(a)) = (out.contains_key(&m.id), shown_on(&m.id)) {
                    out.insert(m.id.clone(), *a);
                }
            }
            out
        }
        WallpaperMode::Sync if from == WallpaperMode::Independent => match from_primary {
            Some(a) => HashMap::from([(ALL_MONITORS.to_string(), *a)]),
            None => existing.clone(),
        },
        _ if existing.is_empty() => {
            from_primary.map(|a| (ALL_MONITORS.to_string(), *a)).into_iter().collect()
        }
        _ => existing.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitors() -> Vec<PlanMonitor> {
        // The primary is deliberately not first.
        vec![
            PlanMonitor { id: "B".into(), rect: Rect::new(3440, 359, 1920, 1080), primary: false },
            PlanMonitor { id: "A".into(), rect: Rect::new(0, 0, 3440, 1440), primary: true },
        ]
    }
    fn media(id: i64) -> Option<PlanMedia> {
        (id < 100).then(|| PlanMedia {
            path: format!("{id}").into(),
            kind: if id >= 10 { MediaKind::Video } else { MediaKind::Image },
        })
    }
    fn on(key: &str, id: i64) -> (String, Assignment) {
        (key.into(), Assignment { wallpaper_id: id, fit: FitMode::Fill })
    }

    #[test]
    fn sync_gives_every_monitor_its_own_surface() {
        let p = build_plan(WallpaperMode::Sync, &[on("*", 10)].into(), &monitors(), media);
        assert_eq!(p.surfaces.len(), 2);
        assert!(p.surfaces.iter().all(|s| s.path.as_os_str() == "10"));
        assert_ne!(p.surfaces[0].rect, p.surfaces[1].rect);
    }

    #[test]
    fn independent_mixes_images_and_videos() {
        let a = [on("A", 1), on("B", 11)].into();
        let p = build_plan(WallpaperMode::Independent, &a, &monitors(), media);
        assert_eq!((p.images.len(), p.surfaces.len()), (1, 1));
        assert_eq!(p.images[0].monitor_id, "A");
        assert_eq!(p.surfaces[0].key, "B");
    }

    #[test]
    fn span_uses_one_surface_over_the_bounds() {
        let p = build_plan(WallpaperMode::Span, &[on("*", 12)].into(), &monitors(), media);
        assert_eq!(p.surfaces.len(), 1);
        assert_eq!(p.surfaces[0].rect, Rect::new(0, 0, 5360, 1440));
        assert_eq!(p.surfaces[0].monitors.len(), 2);
    }

    #[test]
    fn missing_media_and_disconnected_monitors_are_skipped() {
        let a = [on("A", 500), on("GONE", 1)].into();
        let p = build_plan(WallpaperMode::Independent, &a, &monitors(), media);
        assert_eq!(p, Plan::default());
    }

    #[test]
    fn sync_follows_the_primary_monitor() {
        let current = [on("A", 1), on("B", 2)].into();
        let old = [on("*", 9)].into();
        let s = seed_on_switch(
            WallpaperMode::Independent, &current, WallpaperMode::Sync, &old, &monitors(),
        );
        assert_eq!(s["*"].wallpaper_id, 1);
    }

    #[test]
    fn independent_keeps_earlier_choices_and_fills_gaps() {
        let current = [on("*", 5)].into();
        let old = [on("B", 2), on("GONE", 3)].into();
        let s = seed_on_switch(
            WallpaperMode::Sync, &current, WallpaperMode::Independent, &old, &monitors(),
        );
        assert_eq!(s["A"].wallpaper_id, 5);
        assert_eq!(s["B"].wallpaper_id, 2);
        assert_eq!(s["GONE"].wallpaper_id, 3);
    }

    #[test]
    fn span_keeps_its_own_wallpaper() {
        let current = [on("*", 5)].into();
        let seeded = seed_on_switch(
            WallpaperMode::Sync, &current, WallpaperMode::Span, &HashMap::new(), &monitors(),
        );
        assert_eq!(seeded["*"].wallpaper_id, 5);
        let kept = seed_on_switch(
            WallpaperMode::Sync, &current, WallpaperMode::Span, &[on("*", 7)].into(), &monitors(),
        );
        assert_eq!(kept["*"].wallpaper_id, 7);
    }
}
