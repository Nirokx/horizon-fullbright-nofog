//! Keeps the mod's Fullbright setting and Horizon's own Fullbright one switch,
//! whichever of the two the player uses. On another's server Horizon holds its
//! switch off: it reads as off and refuses every change, and the mod leaves it
//! so until the player is back in a world of their own.

/// Horizon's Fullbright.
pub trait Switch {
    /// Whether it is on as the player sees it: never while it is held off.
    fn shown(&self) -> bool;
    /// Sets it; false, changing nothing, while it is held off.
    fn set(&mut self, on: bool) -> bool;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brightness {
    /// Not compared yet.
    #[default]
    Start,
    /// Both had this value last tick.
    Agreed(bool),
    /// The server holds Horizon's switch off; the setting is applied after.
    Held,
}

impl Brightness {
    /// One tick with the mod's setting at `wanted`: the value the setting must
    /// take when the player used Horizon's switch instead.
    pub fn sync(&mut self, wanted: bool, switch: &mut impl Switch) -> Option<bool> {
        let shown = switch.shown();
        match *self {
            Self::Start if shown || !wanted => {
                *self = Self::Agreed(shown);
                return (shown != wanted).then_some(shown);
            }
            Self::Agreed(last) if last == wanted => {
                if shown == last {
                    return None;
                }
                // Gone off: by the player, or held off, which refuses this too.
                if !shown && !switch.set(false) {
                    *self = Self::Held;
                    return None;
                }
                *self = Self::Agreed(shown);
                return Some(shown);
            }
            _ => {}
        }
        *self = if switch.set(wanted) {
            Self::Agreed(wanted)
        } else {
            Self::Held
        };
        None
    }

    /// The mod is turned off: its Fullbright goes off, as soon as it may.
    pub fn release(&mut self, switch: &mut impl Switch) {
        *self = match *self {
            Self::Agreed(true) | Self::Held if !switch.set(false) => Self::Held,
            _ => Self::Start,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Horizon's switch, as `Game::fullbright` and `Game::set_fullbright` have it.
    #[derive(Default)]
    struct Fake {
        on: bool,
        held: bool,
        writes: u32,
    }
    impl Switch for Fake {
        fn shown(&self) -> bool {
            self.on && !self.held
        }
        fn set(&mut self, on: bool) -> bool {
            if !self.held {
                self.on = on;
                self.writes += 1;
            }
            !self.held
        }
    }

    #[test]
    fn a_kept_setting_applies_at_start_and_is_written_once() {
        let (mut b, mut game) = (Brightness::default(), Fake::default());
        for _ in 0..3 {
            assert_eq!(b.sync(true, &mut game), None);
        }
        assert!(game.on);
        assert_eq!(game.writes, 1);
        assert_eq!(b.sync(false, &mut game), None);
        assert!(!game.on);
    }

    #[test]
    fn horizons_switch_moves_the_setting() {
        let mut game = Fake {
            on: true,
            ..Fake::default()
        };
        let mut b = Brightness::default();
        assert_eq!(b.sync(false, &mut game), Some(true));
        assert_eq!(b.sync(true, &mut game), None);
        game.on = false;
        assert_eq!(b.sync(true, &mut game), Some(false));
        assert_eq!(b.sync(false, &mut game), None);
        game.on = true;
        assert_eq!(b.sync(false, &mut game), Some(true));
    }

    #[test]
    fn a_server_holding_it_off_keeps_the_choice_for_later() {
        let (mut b, mut game) = (Brightness::default(), Fake::default());
        b.sync(true, &mut game);
        game.held = true;
        for _ in 0..3 {
            assert_eq!(b.sync(true, &mut game), None);
            assert!(!game.shown());
        }
        game.held = false;
        assert_eq!(b.sync(true, &mut game), None);
        assert!(game.shown());
    }

    #[test]
    fn a_toggle_while_held_applies_after() {
        let (mut b, mut game) = (Brightness::default(), Fake::default());
        b.sync(true, &mut game);
        game.held = true;
        b.sync(true, &mut game);
        assert_eq!(b.sync(false, &mut game), None);
        game.held = false;
        assert_eq!(b.sync(false, &mut game), None);
        assert!(!game.on);

        game.held = true;
        b.sync(false, &mut game);
        assert_eq!(b.sync(true, &mut game), None);
        assert!(!game.shown());
        game.held = false;
        b.sync(true, &mut game);
        assert!(game.shown());
    }

    #[test]
    fn turning_the_mod_off_turns_its_fullbright_off_even_after_a_hold() {
        let (mut b, mut game) = (Brightness::default(), Fake::default());
        b.sync(true, &mut game);
        game.held = true;
        b.release(&mut game);
        game.held = false;
        b.release(&mut game);
        assert!(!game.on);
        // From then on Horizon's switch is the player's alone.
        game.on = true;
        b.release(&mut game);
        assert!(game.on);
    }
}
