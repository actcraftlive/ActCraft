//! WLED presets: a preset saved on a WLED device (its own effect, colours and brightness), kept in
//! the show under a name, so a pad, a remote action, a controller button or a DMX trigger recalls
//! it by name. The engine only asks; the host sends the request to the device (the engine does no
//! network I/O) and takes the asks with [`Engine::take_wled_recalls`].

use actcraft_command::params as p;
use actcraft_command::{CommandError, CommandResult};
use actcraft_show::WledPreset;
use actcraft_show::limits::MAX_WLED_PRESETS;
use serde_json::{Value, json};

use crate::Engine;

fn invalid(msg: impl Into<String>) -> CommandError {
    CommandError::InvalidParams(msg.into())
}

fn failed(msg: impl Into<String>) -> CommandError {
    CommandError::Failed(msg.into())
}

/// Recalls asked for and not yet taken by the host, at most this many (a held key or a burst of
/// MIDI can't pile up requests).
const MAX_WAITING: usize = 64;

impl Engine {
    /// The WLED presets asked for since the last call: each device's address and the preset's
    /// number there, oldest first.
    pub fn take_wled_recalls(&mut self) -> Vec<(String, u16)> {
        std::mem::take(&mut self.wled_recalls)
    }

    /// Asks the host to recall a preset (a device's address and the preset's number); the
    /// oldest ask goes when too many wait.
    pub(crate) fn ask_wled_recall(&mut self, ask: (String, u16)) {
        if self.wled_recalls.len() >= MAX_WAITING {
            self.wled_recalls.remove(0);
        }
        self.wled_recalls.push(ask);
    }
}

/// `wled.preset_add {name, address, preset}`: the preset numbered `preset` (1-250) on the WLED
/// device at `address`, kept in the show as `name`.
pub fn wled_preset_add(e: &mut Engine, prm: &Value) -> CommandResult {
    let name = p::str_max(prm, "name", 64)?.trim().to_owned();
    if name.is_empty() {
        return Err(invalid("a WLED preset needs a name"));
    }
    let address = p::str_max(prm, "address", 64)?.trim().to_owned();
    if address.parse::<std::net::Ipv4Addr>().is_err() {
        return Err(invalid("`address` must be a WLED device's address, like 192.168.1.50"));
    }
    let preset = u16::try_from(p::i64_in(prm, "preset", 1, 250)?).unwrap_or(1);
    if e.show.wled_presets.iter().any(|w| w.name == name) {
        return Err(invalid("the show already has a WLED preset of that name"));
    }
    if e.show.wled_presets.len() >= MAX_WLED_PRESETS {
        return Err(failed("a show holds at most 256 WLED presets"));
    }
    e.show.wled_presets.push(WledPreset { name, address, preset, ..WledPreset::default() });
    e.mark_changed();
    Ok(json!({"wled_preset": e.show.wled_presets.len() - 1}))
}

/// `wled.preset_remove {wled_preset}`.
pub fn wled_preset_remove(e: &mut Engine, prm: &Value) -> CommandResult {
    let i = p::index(prm, "wled_preset", e.show.wled_presets.len())?;
    e.show.wled_presets.remove(i);
    e.mark_changed();
    Ok(Value::Null)
}

/// `wled.preset_list`: the show's WLED presets.
pub fn wled_preset_list(e: &mut Engine, _prm: &Value) -> CommandResult {
    Ok(Value::Array(
        e.show.wled_presets.iter().map(|w| json!({"name": w.name, "address": w.address, "preset": w.preset})).collect(),
    ))
}

/// `wled.preset_recall {wled_preset}`: asks its device to show it now.
pub fn wled_preset_recall(e: &mut Engine, prm: &Value) -> CommandResult {
    let i = p::index(prm, "wled_preset", e.show.wled_presets.len())?;
    let Some(w) = e.show.wled_presets.get(i) else { return Err(invalid("no such WLED preset")) };
    let ask = (w.address.clone(), w.preset);
    e.ask_wled_recall(ask);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        Engine::new(Box::new(crate::MemoryServices::default()))
    }

    #[test]
    fn wled_presets_are_kept_by_name_and_recalled_through_the_host() {
        let mut e = engine();
        let add = |e: &mut Engine, prm: Value| e.run("wled.preset_add", &prm);
        assert_eq!(
            add(&mut e, json!({"name": "Strip: Party", "address": "192.168.1.21", "preset": 2})).ok(),
            Some(json!({"wled_preset": 0}))
        );
        assert!(
            add(&mut e, json!({"name": "Strip: Party", "address": "192.168.1.21", "preset": 3})).is_err(),
            "same name"
        );
        assert!(add(&mut e, json!({"name": " ", "address": "192.168.1.21", "preset": 3})).is_err());
        assert!(add(&mut e, json!({"name": "X", "address": "wled.local", "preset": 3})).is_err());
        assert!(add(&mut e, json!({"name": "X", "address": "192.168.1.21", "preset": 0})).is_err());
        assert!(add(&mut e, json!({"name": "X", "address": "192.168.1.21", "preset": 251})).is_err());
        assert!(e.take_wled_recalls().is_empty());
        assert!(e.run("wled.preset_recall", &json!({"wled_preset": 0})).is_ok());
        assert!(e.run("wled.preset_recall", &json!({"wled_preset": 1})).is_err());
        assert_eq!(e.take_wled_recalls(), vec![("192.168.1.21".to_owned(), 2)]);
        assert!(e.take_wled_recalls().is_empty(), "taken once");
        // A burst can't pile up.
        for _ in 0..200 {
            let _ = e.run("wled.preset_recall", &json!({"wled_preset": 0}));
        }
        assert_eq!(e.take_wled_recalls().len(), MAX_WAITING);
        let list = e.run("wled.preset_list", &Value::Null).ok().unwrap_or_default();
        assert_eq!(list, json!([{"name": "Strip: Party", "address": "192.168.1.21", "preset": 2}]));
        let back = actcraft_show::Show::from_bytes(&e.show.to_bytes()).map(|s| s.wled_presets).unwrap_or_default();
        assert_eq!(back, e.show.wled_presets);
        assert!(e.run("wled.preset_remove", &json!({"wled_preset": 0})).is_ok());
        assert!(e.show.wled_presets.is_empty());
    }

    /// A cue recalls it when it goes, also from the song's lighting lane, each time it goes.
    #[test]
    fn a_cue_recalls_a_wled_preset_each_time_it_goes() {
        let mut e = engine();
        let _ = e.run("wled.preset_add", &json!({"name": "Strip: Calm", "address": "192.168.1.21", "preset": 5}));
        let _ = e.run("fixture.add", &json!({"kind": "dimmer", "universe": 1}));
        let _ = e.run("preset.store", &json!({"name": "Dark"}));
        let _ = e.run("cue_list.add", &json!({"name": "Main"}));
        let _ = e.run("cue.add", &json!({"list": 0, "preset": 0, "name": "Verse"}));
        let _ = e.run("cue.add", &json!({"list": 0, "preset": 0, "name": "Chorus"}));
        assert!(e.run("cue.set", &json!({"list": 0, "cue": 0, "starts": ["Strip: Calm"]})).is_ok());
        assert!(e.run("cue.set", &json!({"list": 0, "cue": 1, "starts": ["Nope"]})).is_err());
        assert!(e.run("cue.go", &json!({"list": 0})).is_ok());
        assert_eq!(e.take_wled_recalls(), vec![("192.168.1.21".to_owned(), 5)]);
        assert!(e.run("cue.go", &json!({"list": 0})).is_ok(), "on to Chorus");
        assert!(e.take_wled_recalls().is_empty(), "Chorus recalls nothing");
        assert!(e.run("cue.jump", &json!({"list": 0, "cue": 0})).is_ok());
        assert_eq!(e.take_wled_recalls().len(), 1, "again when the cue goes again");
    }

    /// A pad, a foot switch, a controller button or a desk channel recalls it by name.
    #[test]
    fn a_pad_and_a_foot_switch_recall_a_wled_preset_by_name() {
        let mut e = engine();
        let _ = e.run("wled.preset_add", &json!({"name": "Party", "address": "192.168.1.21", "preset": 2}));
        let pad = json!({"label": "Party", "command": "wled.preset_recall", "target": "Party"});
        assert!(e.run("pad.add", &pad).is_ok());
        assert!(e.run("pad.add", &json!({"label": "X", "command": "wled.preset_recall", "target": "Nope"})).is_err());
        let note = json!({"kind": "note", "number": 40, "command": "wled.preset_recall", "target": "Party"});
        assert!(e.run("remote.add", &note).is_ok());
        assert!(e.run("pad.press", &json!({"pad": 0})).is_ok());
        assert_eq!(e.midi_in(&[0x90, 40, 100]), 1);
        assert_eq!(e.take_wled_recalls(), vec![("192.168.1.21".to_owned(), 2), ("192.168.1.21".to_owned(), 2)]);
    }
}
