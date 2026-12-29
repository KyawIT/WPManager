use serde::Serialize;

/// Everything that can stop a video. A video plays only when no reason applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseReason {
    User,
    Locked,
    Suspended,
    DisplayOff,
    Battery,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemState {
    pub user_paused: bool,
    pub locked: bool,
    pub suspended: bool,
    pub display_off: bool,
    pub on_battery: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicySettings {
    pub pause_on_fullscreen: bool,
    pub pause_on_battery: bool,
}

/// Reasons that apply to every surface.
pub fn global_reasons(s: &SystemState, cfg: &PolicySettings) -> Vec<PauseReason> {
    [
        (s.user_paused, PauseReason::User),
        (s.locked, PauseReason::Locked),
        (s.suspended, PauseReason::Suspended),
        (s.display_off, PauseReason::DisplayOff),
        (s.on_battery && cfg.pause_on_battery, PauseReason::Battery),
    ]
    .into_iter()
    .filter_map(|(on, r)| on.then_some(r))
    .collect()
}

/// Reasons for one surface. A spanning surface is only covered when *all* its monitors are.
pub fn surface_reasons(
    s: &SystemState,
    cfg: &PolicySettings,
    monitors_covered: &[bool],
) -> Vec<PauseReason> {
    let mut reasons = global_reasons(s, cfg);
    let covered = !monitors_covered.is_empty() && monitors_covered.iter().all(|c| *c);
    if cfg.pause_on_fullscreen && covered {
        reasons.push(PauseReason::Fullscreen);
    }
    reasons
}

#[cfg(test)]
mod tests {
    use super::*;
    const CFG: PolicySettings = PolicySettings { pause_on_fullscreen: true, pause_on_battery: true };

    #[test]
    fn plays_when_nothing_applies() {
        assert!(surface_reasons(&SystemState::default(), &CFG, &[false]).is_empty());
    }

    #[test]
    fn unlocking_does_not_override_the_user() {
        let mut s = SystemState { user_paused: true, locked: true, ..Default::default() };
        assert_eq!(surface_reasons(&s, &CFG, &[]), [PauseReason::User, PauseReason::Locked]);
        s.locked = false;
        assert_eq!(surface_reasons(&s, &CFG, &[]), [PauseReason::User]);
    }

    #[test]
    fn span_pauses_only_when_every_monitor_is_covered() {
        let s = SystemState::default();
        assert!(surface_reasons(&s, &CFG, &[true, false]).is_empty());
        assert_eq!(surface_reasons(&s, &CFG, &[true, true]), [PauseReason::Fullscreen]);
    }

    #[test]
    fn settings_disable_optional_reasons() {
        let cfg = PolicySettings { pause_on_fullscreen: false, pause_on_battery: false };
        let s = SystemState { on_battery: true, ..Default::default() };
        assert!(surface_reasons(&s, &cfg, &[true]).is_empty());
        assert_eq!(surface_reasons(&s, &CFG, &[false]), [PauseReason::Battery]);
    }
}
