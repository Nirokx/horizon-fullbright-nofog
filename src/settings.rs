//! The mod's settings and its commands as plain values.

/// The settings, by the keys they are stored under.
pub const FULLBRIGHT: &str = "fullbright";
pub const NOFOG: &str = "nofog";
pub const FLUIDS: &str = "fluids";

/// Where the fog starts while NoFog is on: past anything the game draws.
const FAR: f32 = 1.0e6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub fullbright: bool,
    pub nofog: bool,
    /// NoFog clears water, lava and powder snow fog too (else the air's only).
    pub fluids: bool,
}

impl Settings {
    /// Each setting by its key.
    pub fn entries(self) -> [(&'static str, bool); 3] {
        [
            (FULLBRIGHT, self.fullbright),
            (NOFOG, self.nofog),
            (FLUIDS, self.fluids),
        ]
    }

    /// Whether NoFog clears this fog: the air's always, the others only with `fluids`.
    pub fn clears(self, atmospheric: bool) -> bool {
        self.nofog && (atmospheric || self.fluids)
    }
}

/// The start and end of a fog that is out of sight.
pub fn cleared_range() -> [f32; 2] {
    [FAR, FAR * 2.0]
}

/// Runs `command` (without its slash) when it is one of the mod's: the
/// settings after it. None for other commands.
pub fn run(before: Settings, command: &str) -> Option<Settings> {
    let mut words = command.split_whitespace();
    let name = words.next()?.to_ascii_lowercase();
    let arg = words.next().map(str::to_ascii_lowercase);
    let mut s = before;
    match (name.as_str(), arg.as_deref()) {
        ("fullbright" | "fb", arg) => s.fullbright = switch(s.fullbright, arg)?,
        ("nofog", Some("fluids")) => s.fluids = !s.fluids,
        ("nofog", arg) => s.nofog = switch(s.nofog, arg)?,
        _ => return None,
    }
    Some(s)
}

/// `on`/`off` set it, nothing toggles it; anything else is not the mod's.
fn switch(now: bool, arg: Option<&str>) -> Option<bool> {
    match arg {
        None | Some("toggle") => Some(!now),
        Some("on") => Some(true),
        Some("off") => Some(false),
        Some(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_toggle_and_set() {
        let off = Settings::default();
        let s = run(off, "fullbright").unwrap();
        assert!(s.fullbright);
        assert!(!run(s, "FB").unwrap().fullbright);
        assert!(run(off, "nofog on").unwrap().nofog);
        assert!(!run(off, "nofog off").unwrap().nofog);
        assert!(run(off, "nofog fluids").unwrap().fluids);
        assert!(run(off, "nofog maybe").is_none());
        assert!(run(off, "gamemode creative").is_none());
        assert!(run(off, "").is_none());
    }

    #[test]
    fn fog_kinds() {
        let air = Settings {
            nofog: true,
            ..Settings::default()
        };
        assert!(air.clears(true));
        assert!(!air.clears(false));
        assert!(
            Settings {
                fluids: true,
                ..air
            }
            .clears(false)
        );
        assert!(!Settings::default().clears(true));
        let [start, end] = cleared_range();
        assert!(end > start && end.is_finite());
    }
}
