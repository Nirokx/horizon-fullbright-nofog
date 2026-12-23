//! Fullbright & NoFog: toggles full brightness and the world's fog, with a key
//! each, `/fullbright` and `/nofog`, or the mod's page in Options > Mods.
mod brightness;
mod settings;

use brightness::{Brightness, Switch};
use mod_api::client::fog::FogType;
use mod_api::{
    self, ClientHost, ClientTickPreEvent, Command, CommandEvent, Flow, Hooks, KeyConflictContext,
    KeyRegistration, RegisterClientCommandsEvent, Registrar, RegistrationContext, RenderFogEvent,
    SettingSpec,
};
use settings::{FLUIDS, FULLBRIGHT, NOFOG, Settings};
use std::sync::{Mutex, PoisonError};

const ID: &str = "fullbright_nofog";

/// A toggle key: its id, label and default, and the command it stands for.
const KEYS: [(&str, &str, &str, &str); 2] = [
    (
        "fullbright",
        "fullbright_nofog.key.fullbright",
        "key.keyboard.g",
        "fullbright",
    ),
    (
        "nofog",
        "fullbright_nofog.key.nofog",
        "key.keyboard.n",
        "nofog",
    ),
];

const COMMANDS: [&str; 10] = [
    "fullbright",
    "fullbright on",
    "fullbright off",
    "fb",
    "fb on",
    "fb off",
    "nofog",
    "nofog on",
    "nofog off",
    "nofog fluids",
];

#[derive(Default)]
struct State {
    brightness: Brightness,
    /// Whether each of `KEYS` was down last tick: holding one toggles once.
    down: [bool; 2],
}

#[derive(Default)]
struct Mod(Mutex<State>);

/// Horizon's own Fullbright, which it holds off on another's server.
struct HorizonFullbright<'a>(&'a mut dyn ClientHost);

impl Switch for HorizonFullbright<'_> {
    fn shown(&self) -> bool {
        self.0.fullbright()
    }
    fn set(&mut self, on: bool) -> bool {
        self.0.set_fullbright(on)
    }
}

fn read(host: &dyn ClientHost) -> Settings {
    let flag = |key| host.setting_bool(key).unwrap_or_default();
    Settings {
        fullbright: flag(FULLBRIGHT),
        nofog: flag(NOFOG),
        fluids: flag(FLUIDS),
    }
}

/// Runs one of the mod's commands and keeps what it changed; false for any other line.
fn run(host: &dyn ClientHost, command: &str) -> bool {
    let before = read(host);
    let Some(after) = settings::run(before, command) else {
        return false;
    };
    for ((key, old), (_, new)) in before.entries().into_iter().zip(after.entries()) {
        if old != new {
            keep(host, key, new);
        }
    }
    true
}

fn keep(host: &dyn ClientHost, key: &str, on: bool) {
    host.set_setting(ID, key, if on { "true" } else { "false" });
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        for (key, default) in Settings::default().entries() {
            let label = format!("fullbright_nofog.setting.{key}");
            let tooltip = format!("{label}.tooltip");
            r.register_setting(SettingSpec::toggle(key, label, default).tooltip(tooltip))
                .expect("the setting is valid");
        }
        for (id, label, key, _) in KEYS {
            r.register_key_mapping(
                KeyRegistration::new(id, key)
                    .label(label)
                    .category("fullbright_nofog.key.category")
                    .context(KeyConflictContext::InGame),
            );
        }
    }

    fn register_client_commands(
        &self,
        host: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        if host.on(ID) {
            event.commands.extend(COMMANDS.map(Command::new));
        }
    }

    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        if host.on(ID) && run(host, event.command) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let state = &mut *state;
        if !host.on(ID) {
            state.brightness.release(&mut HorizonFullbright(host));
            return;
        }
        for ((id, _, _, command), down) in KEYS.into_iter().zip(&mut state.down) {
            let mut clicked = false;
            // The keyboard's repeats of a held key are clicks too.
            while host.consume_click(ID, id) {
                clicked = true;
            }
            if clicked && !*down {
                run(host, command);
            }
            *down = host.is_down(ID, id);
        }
        let wanted = host.setting_bool(FULLBRIGHT).unwrap_or_default();
        let moved = state
            .brightness
            .sync(wanted, &mut HorizonFullbright(host));
        if let Some(on) = moved {
            keep(host, FULLBRIGHT, on);
        }
    }

    /// The final fog, pushed past the view while NoFog is on. Its colour and the
    /// sky and cloud fade stay as they are.
    fn render_fog(&self, host: &dyn ClientHost, event: &mut RenderFogEvent<'_>) {
        if !host.on(ID) || !read(host).clears(event.fog_type == FogType::Atmospheric) {
            return;
        }
        let [start, end] = settings::cleared_range();
        event.fog.environmental_start = start;
        event.fog.environmental_end = end;
        event.fog.render_distance_start = start;
        event.fog.render_distance_end = end;
    }
}
