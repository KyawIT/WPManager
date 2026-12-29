use windows::UI::Color;
use windows::UI::ViewManagement::{UIColorType, UISettings};

pub struct Accent {
    /// Lighter shade Windows uses for controls in dark mode.
    pub on_dark: String,
    /// Darker shade Windows uses for controls in light mode.
    pub on_light: String,
}

pub fn system_accent() -> crate::error::Result<Accent> {
    let ui = UISettings::new()?;
    let hex = |Color { R, G, B, .. }: Color| format!("#{R:02x}{G:02x}{B:02x}");
    Ok(Accent {
        on_dark: hex(ui.GetColorValue(UIColorType::AccentLight2)?),
        on_light: hex(ui.GetColorValue(UIColorType::AccentDark1)?),
    })
}
