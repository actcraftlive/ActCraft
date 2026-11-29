//! The Settings window: audio device and outputs, metronome, playback and library. Everything
//! but the device choice is an engine command; the device is the host's (it owns the stream).

use actcraft_engine::Engine;
use actcraft_library::queue::DoubleTap;
use actcraft_show::{RemoteKind, RemoteTrigger};
use egui::{RichText, Ui};
use serde_json::json;

use crate::help_view::{Topic, help_button, section_title};
use crate::{ActCraftApp, edit_text, tr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tab {
    #[default]
    Audio,
    Metronome,
    Voice,
    Playback,
    Midi,
    Macros,
    Library,
    Lighting,
    Band,
}

impl Tab {
    /// The part of the help that explains this tab (its **?** button).
    fn help(self) -> Topic {
        match self {
            Tab::Audio => Topic::Mixer,
            Tab::Metronome | Tab::Playback => Topic::SongDetails,
            Tab::Voice => Topic::SpokenCues,
            Tab::Midi => Topic::Midi,
            Tab::Macros => Topic::Macros,
            Tab::Library => Topic::Library,
            Tab::Lighting => Topic::DmxOutput,
            Tab::Band => Topic::BandLink,
        }
    }

    /// A tab by its English name in lower case.
    pub(crate) fn named(name: &str) -> Option<Tab> {
        Some(match name {
            "audio" => Tab::Audio,
            "metronome" => Tab::Metronome,
            "voice" => Tab::Voice,
            "playback" => Tab::Playback,
            "midi" => Tab::Midi,
            "macros" => Tab::Macros,
            "library" => Tab::Library,
            "lighting" => Tab::Lighting,
            "band" => Tab::Band,
            _ => return None,
        })
    }
}

/// A remote action being put together: its trigger (channel 0 for any) and command, and whether
/// it waits to learn the trigger from the controller.
#[derive(Debug, Clone, Default)]
pub(crate) struct RemoteDraft {
    pub kind: RemoteKind,
    pub channel: u8,
    pub number: u8,
    pub aim: AimDraft,
    pub learning: bool,
}

/// The command a trigger runs, being chosen: a MIDI remote action, a controller button and a DMX
/// trigger all pick it the same way.
#[derive(Debug, Clone, Default)]
pub(crate) struct AimDraft {
    pub command: String,
    /// The preset, hit, cue list, sequence or macro the command acts on, by name; empty for none.
    pub target: String,
    /// For going to a cue: its place in the cue list.
    pub cue: usize,
}

/// The visible labels of one place the command is picked in. Each place has its own, so two
/// pickers on one settings page never share a name.
pub(crate) struct AimLabels {
    /// Keeps the combo boxes of each place apart.
    pub salt: &'static str,
    pub runs: &'static str,
    pub acts_on: &'static str,
    pub cue: &'static str,
}

impl AimDraft {
    /// Whether it can be added: a command chosen, and for one that needs what it acts on, that
    /// (and for going to a cue, a cue of the list).
    pub fn ready(&self, e: &Engine) -> bool {
        use actcraft_engine::remote::{Thing, runnable, thing_of};
        !self.command.is_empty()
            && match thing_of(&self.command) {
                None => true,
                Some(Thing::Cue) => {
                    e.show.cue_lists.iter().find(|l| l.name == self.target).is_some_and(|l| self.cue < l.cues.len())
                }
                Some(_) => !self.target.is_empty() || runnable(&self.command),
            }
    }

    /// Puts `command`, and `target` and `cue` when chosen, into a command's params.
    pub fn put_into(&self, prm: &mut serde_json::Value) {
        use actcraft_engine::remote::{Thing, thing_of};
        prm["command"] = json!(self.command);
        if !self.target.is_empty() {
            prm["target"] = json!(self.target);
        }
        if thing_of(&self.command) == Some(Thing::Cue) {
            prm["cue"] = json!(self.cue);
        }
    }

    /// The pickers, in the row the caller lays out: the command, then what it acts on and the
    /// cue when the command takes them.
    pub fn ui(&mut self, ui: &mut Ui, e: &Engine, labels: &AimLabels) {
        use actcraft_engine::remote::{runnable, thing_of};
        let label = ui.label(labels.runs);
        let mut commands: Vec<(&'static str, &'static str)> = actcraft_engine::registry()
            .iter()
            .filter(|c| runnable(c.spec.id) || thing_of(c.spec.id).is_some())
            .map(|c| (c.spec.id, tr(c.spec.label)))
            .collect();
        commands.sort_by(|a, b| a.1.cmp(b.1));
        let current = commands.iter().find(|c| c.0 == self.command).map_or(tr("Choose a command"), |c| c.1);
        egui::ComboBox::from_id_salt((labels.salt, "command"))
            .width(260.0)
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (id, name) in &commands {
                    if ui.selectable_label(self.command == *id, *name).clicked() && self.command != *id {
                        self.command = (*id).to_owned();
                        self.target.clear();
                        self.cue = 0;
                    }
                }
            })
            .response
            .labelled_by(label.id);
        self.target_ui(ui, e, labels);
    }

    /// What the chosen command acts on, and the cue, for a command that acts on one preset, hit,
    /// cue list...; nothing for any other.
    pub fn target_ui(&mut self, ui: &mut Ui, e: &Engine, labels: &AimLabels) {
        use actcraft_engine::remote::{Thing, names, runnable, thing_of};
        let Some(thing) = thing_of(&self.command) else { return };
        let can_leave_out = runnable(&self.command);
        let not_chosen = tr("Not chosen");
        let label = ui.label(labels.acts_on);
        let shown = if self.target.is_empty() {
            if can_leave_out { not_chosen } else { tr("Choose") }
        } else {
            self.target.as_str()
        };
        let r = egui::ComboBox::from_id_salt((labels.salt, "target"))
            .width(200.0)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if can_leave_out {
                    ui.selectable_value(&mut self.target, String::new(), not_chosen);
                }
                for name in names(e, thing) {
                    if ui.selectable_label(self.target == name, &name).clicked() && self.target != name {
                        self.target = name;
                        self.cue = 0;
                    }
                }
            })
            .response
            .labelled_by(label.id);
        if can_leave_out {
            r.on_hover_text(tr(
                "Not chosen, it does what the command does by itself: the first cue list, or every sequence",
            ));
        }
        if thing == Thing::Cue {
            let cues: Vec<String> = e
                .show
                .cue_lists
                .iter()
                .find(|l| l.name == self.target)
                .map(|l| l.cues.iter().enumerate().map(|(i, c)| format!("{} {}", i + 1, c.name)).collect())
                .unwrap_or_default();
            self.cue = self.cue.min(cues.len().saturating_sub(1));
            let label = ui.label(labels.cue);
            egui::ComboBox::from_id_salt((labels.salt, "cue"))
                .width(160.0)
                .selected_text(cues.get(self.cue).cloned().unwrap_or_default())
                .show_ui(ui, |ui| {
                    for (i, c) in cues.iter().enumerate() {
                        ui.selectable_value(&mut self.cue, i, c);
                    }
                })
                .response
                .labelled_by(label.id);
        }
    }
}

/// A trigger's command in words, with what it acts on: "Recall a preset · Warm",
/// "Go to a cue · Main · Cue 2".
pub(crate) fn aim_words(command: &str, target: &str, cue: Option<usize>) -> String {
    let label = actcraft_engine::registry().get(command).map_or(command, |c| c.spec.label);
    let mut words = tr(label).to_owned();
    if !target.is_empty() {
        words = format!("{words} \u{b7} {target}");
    }
    if let Some(c) = cue {
        words = format!("{words} \u{b7} {} {}", tr("Cue"), c + 1);
    }
    words
}

impl RemoteDraft {
    /// Takes a learnt trigger (with its channel) and stops waiting.
    pub fn learn(&mut self, t: RemoteTrigger) {
        self.kind = t.kind;
        self.number = t.number;
        self.channel = t.channel.map_or(0, |c| c + 1);
        self.learning = false;
    }
}

fn kind_id(k: RemoteKind) -> &'static str {
    match k {
        RemoteKind::Note => "note",
        RemoteKind::Cc => "cc",
        RemoteKind::Program => "program",
    }
}

fn kind_text(k: RemoteKind) -> &'static str {
    match k {
        RemoteKind::Note => tr("Note"),
        RemoteKind::Cc => tr("Controller"),
        RemoteKind::Program => tr("Program change"),
    }
}

/// A trigger in words: "Note 36, channel 10", "Controller 64, any channel".
fn trigger_text(t: &RemoteTrigger) -> String {
    let channel = match t.channel {
        Some(c) => actcraft_engine::fill(tr("channel {channel}"), &[("channel", &(c + 1).to_string())]),
        None => tr("any channel").to_owned(),
    };
    format!("{} {}, {channel}", kind_text(t.kind), t.number)
}

/// Speech languages offered for spoken cues: (code, name in that language); empty is the
/// computer's own.
const VOICE_LANGUAGES: [(&str, &str); 6] =
    [("", ""), ("de", "Deutsch"), ("en", "English"), ("fr", "Français"), ("es", "Español"), ("it", "Italiano")];

/// Name of an output pair for a bus routed to `first` (0-based) on a device with `channels`.
fn output_label(first: u16, channels: u16) -> String {
    if channels <= 1 {
        return tr("Output 1").to_owned();
    }
    // A pair the interface doesn't have plays on 1/2, as the renderer does.
    let first = if first.saturating_add(1) < channels { first } else { 0 };
    format!("{} {}/{}", tr("Outputs"), first + 1, first + 2)
}

impl ActCraftApp {
    pub(crate) fn settings_window(&mut self, ctx: &egui::Context, e: &mut Engine) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        egui::Window::new(tr("Settings"))
            .open(&mut open)
            .default_width(680.0)
            .default_height(600.0)
            .min_height(420.0)
            .collapsible(false)
            .show(ctx, |ui| {
                self.language_row(ui);
                ui.separator();
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (Tab::Audio, tr("Audio")),
                        (Tab::Metronome, tr("Metronome")),
                        (Tab::Voice, tr("Spoken cues")),
                        (Tab::Playback, tr("Playback")),
                        (Tab::Midi, tr("MIDI")),
                        (Tab::Macros, tr("Macros")),
                        (Tab::Library, tr("Library")),
                        (Tab::Lighting, tr("Lighting")),
                        (Tab::Band, tr("Band")),
                    ] {
                        ui.selectable_value(&mut self.settings_tab, tab, label);
                    }
                    help_button(ui, self.settings_tab.help());
                });
                ui.separator();
                // A long tab scrolls inside the window instead of running off the screen.
                egui::ScrollArea::vertical().id_salt("settings-scroll").auto_shrink([false, true]).show(ui, |ui| {
                    match self.settings_tab {
                        Tab::Audio => self.audio_settings(ui, e),
                        Tab::Metronome => self.metronome_settings(ui, e),
                        Tab::Voice => self.voice_settings(ui, e),
                        Tab::Playback => self.playback_settings(ui, e),
                        Tab::Midi => self.midi_settings(ui, e),
                        Tab::Macros => self.macro_settings(ui, e),
                        Tab::Library => self.library_settings(ui, e),
                        Tab::Lighting => self.lighting_settings(ui, e),
                        Tab::Band => self.band_settings(ui),
                    }
                });
            });
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.settings_open = false;
        }
    }

    /// Spoken cues: the computer's voice says a song's title and each part's words.
    fn voice_settings(&mut self, ui: &mut Ui, e: &mut Engine) {
        let t = self.tokens;
        let v = e.show.voice.clone();
        ui.label(
            RichText::new(tr("The computer's own voice says a song's title when it starts (tick “Announce the title” in the song details) and a part's words shortly before it begins (the “Spoken” column of the regions, such as “Chorus” or “End 3 2 1”). Each phrase is spoken once and kept."))
                .color(t.text_dim),
        );
        ui.add_space(6.0);
        let mut enabled = v.enabled;
        if ui.checkbox(&mut enabled, tr("Spoken cues on")).changed() {
            self.run(e, "voice.set", json!({"enabled": enabled}));
        }
        egui::Grid::new("voice-grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label(tr("Voice goes to bus"));
            let current = e.show.buses.get(usize::from(v.bus)).map_or_else(String::new, |b| b.name.clone());
            egui::ComboBox::from_id_salt("voice-bus").selected_text(current).show_ui(ui, |ui| {
                for (b, bus) in e.show.buses.clone().iter().enumerate() {
                    if ui.selectable_label(usize::from(v.bus) == b, &bus.name).clicked() {
                        self.run(e, "voice.set", json!({"bus": b}));
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Voice volume"));
            let mut vol = v.volume_db;
            if ui.add(egui::Slider::new(&mut vol, -40.0..=12.0).suffix(" dB")).changed() {
                self.run(e, "voice.set", json!({"volume_db": vol}));
            }
            ui.end_row();
            ui.label(tr("Speak before a part"));
            let mut lead = u32::from(v.lead_beats);
            if ui.add(egui::DragValue::new(&mut lead).range(0..=32).suffix(format!(" {}", tr("beats")))).changed() {
                self.run(e, "voice.set", json!({"lead_beats": lead}));
            }
            ui.end_row();
            ui.label(tr("Speech language"));
            let name =
                |code: &str, n: &str| if code.is_empty() { tr("The computer's own").to_owned() } else { n.to_owned() };
            let shown = VOICE_LANGUAGES
                .iter()
                .find(|(c, _)| *c == v.language)
                .map_or_else(|| v.language.clone(), |(c, n)| name(c, n));
            egui::ComboBox::from_id_salt("voice-language").selected_text(shown).show_ui(ui, |ui| {
                for (code, n) in VOICE_LANGUAGES {
                    if ui.selectable_label(v.language == code, name(code, n)).clicked() {
                        self.run(e, "voice.set", json!({"language": code}));
                    }
                }
            });
            ui.end_row();
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(e.current_song.is_some(), egui::Button::new(tr("Speak this song's cues now")))
                .on_hover_text(tr("They are also made when the song loads"))
                .clicked()
            {
                self.run(e, "voice.prepare", serde_json::Value::Null);
            }
            let pending = e.voices_pending();
            if pending > 0 {
                ui.spinner();
                let n = pending.to_string();
                ui.label(actcraft_engine::fill(tr("{count} phrases being spoken…"), &[("count", &n)]));
            }
        });
    }

    /// The window's language; the host keeps the choice on this computer.
    fn language_row(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Language")).strong());
            // Language names are in their own language; only "System language" is translated.
            let shown = |value: &str, name: &str| {
                if value == crate::i18n::SYSTEM { tr("System language").to_owned() } else { name.to_owned() }
            };
            let choices = crate::i18n::choices();
            let current = choices
                .iter()
                .find(|(v, _)| *v == self.platform.language)
                .map_or_else(|| "English".to_owned(), |(v, n)| shown(v, n));
            egui::ComboBox::from_id_salt("language").width(200.0).selected_text(current).show_ui(ui, |ui| {
                for (value, name) in &choices {
                    if ui.selectable_label(self.platform.language == *value, shown(value, name)).clicked() {
                        self.platform.language.clone_from(value);
                        crate::i18n::set_language(value);
                        self.language_request = Some(value.clone());
                    }
                }
            });
            ui.label(
                RichText::new(tr("More languages: add a language file (see docs/translating.md)"))
                    .color(self.tokens.text_dim),
            );
        });
    }

    fn audio_settings(&mut self, ui: &mut Ui, e: &mut Engine) {
        let t = self.tokens;
        ui.label(RichText::new(tr("Audio interface")).strong());
        let current = self.platform.audio_device.clone().unwrap_or_else(|| tr("No output").to_owned());
        egui::ComboBox::from_id_salt("audio-device").width(360.0).selected_text(current).show_ui(ui, |ui| {
            if ui.selectable_label(self.platform.device_id.is_none(), tr("System default")).clicked() {
                self.device_request = Some(None);
            }
            for (id, name) in self.platform.devices.clone() {
                let selected = self.platform.device_id.as_deref() == Some(id.as_str());
                if ui.selectable_label(selected, &name).clicked() {
                    self.device_request = Some(Some(id));
                }
            }
        });
        let channels = self.platform.output_channels;
        ui.label(
            RichText::new(format!(
                "{} {} \u{00b7} {} Hz",
                channels,
                if channels == 1 { tr("output channel") } else { tr("output channels") },
                self.platform.sample_rate
            ))
            .color(t.text_dim),
        );
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Output buses")).strong());
        ui.label(RichText::new(tr("Each track goes to a bus (chosen on its mixer strip); each bus goes to a pair of outputs on the interface.")).color(t.text_dim));
        egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
            egui::Grid::new("buses").num_columns(4).spacing([12.0, 6.0]).striped(true).show(ui, |ui| {
                ui.label(RichText::new(tr("Bus")).strong());
                ui.label(RichText::new(tr("Goes to")).strong());
                ui.label(RichText::new(tr("Volume")).strong());
                ui.label(RichText::new(tr("Mute")).strong());
                ui.end_row();
                for (b, bus) in e.show.buses.clone().iter().enumerate() {
                    if let Some(name) =
                        edit_text(ui, tr("Bus name"), egui::Id::unique(("bus-name", b)), &bus.name, 140.0)
                    {
                        let _ = e.run("bus.set", &json!({"bus": b, "name": name}));
                    }
                    let pairs = (channels.max(1) / 2).max(1);
                    egui::ComboBox::from_id_salt(("bus-out", b))
                        .width(140.0)
                        .selected_text(output_label(bus.output, channels))
                        .show_ui(ui, |ui| {
                            for pair in 0..pairs {
                                let first = pair * 2;
                                if ui.selectable_label(bus.output == first, output_label(first, channels)).clicked() {
                                    let _ = e.run("bus.set", &json!({"bus": b, "output": first}));
                                }
                            }
                        });
                    let mut vol = bus.volume_db;
                    if ui.add(egui::Slider::new(&mut vol, -60.0..=12.0).suffix(" dB")).changed() {
                        let _ = e.run("bus.set", &json!({"bus": b, "volume_db": vol}));
                    }
                    let mut mute = bus.mute;
                    if ui.checkbox(&mut mute, "").on_hover_text(tr("Mute this bus")).changed() {
                        let _ = e.run("bus.set", &json!({"bus": b, "mute": mute}));
                    }
                    ui.end_row();
                }
            });
        });
    }

    fn metronome_settings(&mut self, ui: &mut Ui, e: &mut Engine) {
        let m = e.show.metronome.clone();
        let mut enabled = m.enabled;
        if ui.checkbox(&mut enabled, tr("Metronome on")).changed() {
            let _ = e.run("metronome.set", &json!({"enabled": enabled}));
        }
        ui.label(
            RichText::new(tr("Each song sets when its click sounds (whole song, count-in only, visual only or off) and how many bars it counts in: see the song details above the mixer."))
                .color(self.tokens.text_dim),
        );
        let mut free = m.run_while_stopped;
        if ui.checkbox(&mut free, tr("Keep clicking while stopped")).changed() {
            let _ = e.run("metronome.set", &json!({"run_while_stopped": free}));
        }
        let mut vol = m.volume_db;
        if ui.add(egui::Slider::new(&mut vol, -60.0..=6.0).suffix(" dB").text(tr("Click volume"))).changed() {
            let _ = e.run("metronome.set", &json!({"volume_db": vol}));
        }
        ui.horizontal(|ui| {
            ui.label(tr("Click goes to bus"));
            let current = e.show.buses.get(usize::from(m.bus)).map_or_else(String::new, |b| b.name.clone());
            egui::ComboBox::from_id_salt("click-bus").selected_text(current).show_ui(ui, |ui| {
                for (b, bus) in e.show.buses.clone().iter().enumerate() {
                    if ui.selectable_label(usize::from(m.bus) == b, &bus.name).clicked() {
                        let _ = e.run("metronome.set", &json!({"bus": b}));
                    }
                }
            });
            let out = e.show.buses.get(usize::from(m.bus)).map_or(0, |b| b.output);
            ui.label(
                RichText::new(format!("({})", output_label(out, self.platform.output_channels)))
                    .color(self.tokens.text_dim),
            );
        });
        // Starting on the beat needs a click that's already running.
        let mut quant = m.quantized_start;
        let check = egui::Checkbox::new(&mut quant, tr("Start playback on the next beat of the running click"));
        if ui.add_enabled(m.run_while_stopped, check).changed() {
            let _ = e.run("metronome.set", &json!({"quantized_start": quant}));
        }
        ui.horizontal(|ui| {
            ui.label(tr("Click timing offset"));
            let mut lat = m.latency_offset_ms;
            if ui
                .add(egui::DragValue::new(&mut lat).range(-500.0..=500.0).speed(0.5).suffix(" ms"))
                .on_hover_text(tr("Positive moves every click earlier (to make up for output latency)"))
                .changed()
            {
                let _ = e.run("metronome.set", &json!({"latency_offset_ms": lat}));
            }
        });
    }

    /// MIDI: the output on this computer, and what time the show sends to it while it plays.
    fn midi_settings(&mut self, ui: &mut Ui, e: &mut Engine) {
        let t = self.tokens;
        ui.label(RichText::new(tr("MIDI output")).strong());
        ui.horizontal(|ui| {
            let none = tr("None");
            let current = self.platform.midi_port.clone().unwrap_or_else(|| none.to_owned());
            let label = ui.label(tr("Send to"));
            egui::ComboBox::from_id_salt("midi-port")
                .width(300.0)
                .selected_text(current)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(self.platform.midi_port.is_none(), none).clicked() {
                        self.midi_request = Some(None);
                    }
                    for name in self.platform.midi_ports.clone() {
                        let selected = self.platform.midi_port.as_deref() == Some(name.as_str());
                        if ui.selectable_label(selected, &name).clicked() {
                            self.midi_request = Some(Some(name));
                        }
                    }
                })
                .response
                .labelled_by(label.id);
            if ui.button(tr("Look again")).on_hover_text(tr("Find MIDI outputs connected since")).clicked() {
                self.midi_refresh = true;
            }
        });
        if self.platform.midi_ports.is_empty() {
            ui.label(RichText::new(tr("No MIDI outputs found on this computer.")).color(t.text_dim));
        }
        ui.label(
            RichText::new(tr("The output is kept on this computer; what is sent is kept with the show."))
                .color(t.text_dim),
        );
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Send while a song plays")).strong());
        let midi = e.show.midi.clone();
        let mut clock = midi.clock;
        if ui
            .checkbox(&mut clock, tr("MIDI Clock"))
            .on_hover_text(tr("24 pulses per beat with start, stop and the song position, so other gear plays in time"))
            .changed()
        {
            self.run(e, "midi.set", serde_json::json!({"clock": clock}));
        }
        ui.horizontal(|ui| {
            let mut timecode = midi.timecode;
            if ui
                .checkbox(&mut timecode, tr("MIDI Timecode"))
                .on_hover_text(tr("The song time as hours, minutes, seconds and frames"))
                .changed()
            {
                self.run(e, "midi.set", serde_json::json!({"timecode": timecode}));
            }
            let label = ui.label(tr("Frames per second"));
            let mut fps = midi.timecode_fps;
            egui::ComboBox::from_id_salt("midi-fps")
                .selected_text(fps.to_string())
                .show_ui(ui, |ui| {
                    for rate in actcraft_show::MidiSettings::RATES {
                        ui.selectable_value(&mut fps, rate, rate.to_string());
                    }
                })
                .response
                .labelled_by(label.id);
            if fps != midi.timecode_fps {
                self.run(e, "midi.set", serde_json::json!({"timecode_fps": fps}));
            }
        });
        ui.horizontal(|ui| {
            let label = ui.label(tr("MIDI file offset"));
            let mut ms = e.show.mixer.midi_latency_offset_ms;
            if ui
                .add(egui::DragValue::new(&mut ms).range(-500.0..=500.0).speed(1.0).suffix(" ms"))
                .labelled_by(label.id)
                .on_hover_text(tr(
                    "Plays the songs' MIDI files earlier (minus) or later, to meet the sound of the gear they drive",
                ))
                .changed()
            {
                self.run(e, "midi.set", serde_json::json!({"latency_offset_ms": ms}));
            }
        });
        ui.add_space(12.0);
        self.remote_settings(ui, e);
        ui.add_space(12.0);
        ui.separator();
        self.gamepad_settings(ui, e);
    }

    /// Game controllers: which are connected, and the buttons that set off commands.
    fn gamepad_settings(&mut self, ui: &mut Ui, e: &mut Engine) {
        let t = self.tokens;
        ui.label(RichText::new(tr("Game controllers")).strong());
        let connected = if self.platform.gamepads.is_empty() {
            tr("None connected: plug one in or pair it, and it shows here.").to_owned()
        } else {
            format!("{} {}", tr("Connected:"), self.platform.gamepads.join(", "))
        };
        ui.label(RichText::new(connected).color(t.text_dim));
        let mut run: Option<(&str, serde_json::Value)> = None;
        egui::Grid::new("gamepad-actions").num_columns(3).striped(true).show(ui, |ui| {
            for (i, a) in e.show.gamepad_actions.iter().enumerate() {
                let button = button_text(&a.button);
                ui.label(button);
                ui.label(aim_words(&a.command, &a.target, a.cue));
                let r = ui.button(tr("Remove"));
                let name = format!("{} ({button})", tr("Remove"));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if r.clicked() {
                    run = Some(("gamepad.remove", serde_json::json!({"action": i})));
                }
                ui.end_row();
            }
        });
        let learning = self.gamepad_learning;
        let d = &mut self.gamepad_draft;
        let mut learn = false;
        ui.horizontal_wrapped(|ui| {
            let label = ui.label(tr("Button"));
            let shown = if d.0.is_empty() { tr("Choose a button").to_owned() } else { button_text(&d.0).to_owned() };
            egui::ComboBox::from_id_salt("gamepad-button")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for b in actcraft_engine::gamepad::GamepadAction::BUTTONS {
                        ui.selectable_value(&mut d.0, (*b).to_owned(), button_text(b));
                    }
                })
                .response
                .labelled_by(label.id);
            let words = if learning { tr("Press a button\u{2026}") } else { tr("Learn a button") };
            learn = ui
                .selectable_label(learning, words)
                .on_hover_text(tr("The next button pressed on a controller is chosen"))
                .clicked();
            // Its own labels: the MIDI remote actions further down this page pick theirs too.
            let labels = AimLabels {
                salt: "gamepad",
                runs: tr("The button runs"),
                acts_on: tr("The button acts on"),
                cue: tr("The button's cue"),
            };
            d.1.ui(ui, e, &labels);
            if ui.add_enabled(!d.0.is_empty() && d.1.ready(e), egui::Button::new(tr("Add button"))).clicked() {
                let mut prm = serde_json::json!({"button": d.0});
                d.1.put_into(&mut prm);
                run = Some(("gamepad.add", prm));
            }
        });
        if learn {
            self.gamepad_learning = !learning;
        }
        self.gamepad_faders_ui(ui, e, &mut run);
        if let Some((id, prm)) = run {
            self.run(e, id, prm);
        }
    }

    /// Sticks and triggers as faders: the ones set, and a row to add one.
    fn gamepad_faders_ui(&mut self, ui: &mut Ui, e: &Engine, run: &mut Option<(&'static str, serde_json::Value)>) {
        use actcraft_show::FaderTarget;
        let moves_text = |fader: &str, bus: u8| match fader {
            "master" => tr("Master volume").to_owned(),
            "song" => tr("Song volume").to_owned(),
            "bus" => actcraft_engine::fill(tr("Bus {bus} volume"), &[("bus", &(u16::from(bus) + 1).to_string())]),
            "lighting" => tr("Lighting master").to_owned(),
            _ => tr("Choose what it moves").to_owned(),
        };
        egui::Grid::new("gamepad-faders").num_columns(3).striped(true).show(ui, |ui| {
            for (i, f) in e.show.gamepad_faders.iter().enumerate() {
                let (fader, bus) = match f.volume {
                    None => ("lighting", 0),
                    Some(FaderTarget::Master) => ("master", 0),
                    Some(FaderTarget::Song) => ("song", 0),
                    Some(FaderTarget::Bus(b)) => ("bus", b),
                };
                let axis = axis_text(&f.axis);
                let moves = moves_text(fader, bus);
                ui.label(axis);
                ui.label(&moves);
                let r = ui.button(tr("Remove"));
                let name = format!("{} ({axis}: {moves})", tr("Remove"));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if r.clicked() {
                    *run = Some(("gamepad.fader_remove", serde_json::json!({"fader": i})));
                }
                ui.end_row();
            }
        });
        let buses = u8::try_from(e.show.buses.len()).unwrap_or(0);
        let d = &mut self.gamepad_fader_draft;
        ui.horizontal_wrapped(|ui| {
            let label = ui.label(tr("Stick or trigger"));
            let shown = if d.0.is_empty() { tr("Choose one").to_owned() } else { axis_text(&d.0).to_owned() };
            egui::ComboBox::from_id_salt("gamepad-axis")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for a in actcraft_engine::gamepad::GamepadFader::AXES {
                        ui.selectable_value(&mut d.0, (*a).to_owned(), axis_text(a));
                    }
                })
                .response
                .labelled_by(label.id);
            let label = ui.label(tr("Moves"));
            egui::ComboBox::from_id_salt("gamepad-moves")
                .selected_text(moves_text(&d.1, d.2))
                .show_ui(ui, |ui| {
                    for f in ["master", "song", "lighting"] {
                        if ui.selectable_label(d.1 == f, moves_text(f, 0)).clicked() {
                            f.clone_into(&mut d.1);
                        }
                    }
                    for b in 0..buses {
                        if ui.selectable_label(d.1 == "bus" && d.2 == b, moves_text("bus", b)).clicked() {
                            "bus".clone_into(&mut d.1);
                            d.2 = b;
                        }
                    }
                })
                .response
                .labelled_by(label.id);
            if ui.add_enabled(!d.0.is_empty() && !d.1.is_empty(), egui::Button::new(tr("Add fader"))).clicked() {
                *run = Some(("gamepad.fader_add", serde_json::json!({"axis": d.0, "fader": d.1, "bus": d.2})));
            }
        });
    }

    /// Macros: named lists of commands, called with `$NAME` at a timecoded lyrics line.
    fn macro_settings(&mut self, ui: &mut Ui, e: &mut Engine) {
        let t = self.tokens;
        ui.label(
            RichText::new(tr(
                "Write $NAME at a timecoded line of a song's lyrics, and the macro NAME runs when playback gets there.",
            ))
            .color(t.text_dim),
        );
        let label_of = |id: &str| tr(actcraft_engine::registry().get(id).map_or(id, |c| c.spec.label)).to_owned();
        let macros = e.show.macros.clone();
        let (mut run, mut remove, mut edit) = (None, None, None);
        egui::Grid::new("macros").num_columns(4).striped(true).show(ui, |ui| {
            for m in &macros {
                ui.label(RichText::new(format!("${}", m.name)).strong());
                let steps: Vec<String> = m.commands.iter().map(|c| label_of(c)).collect();
                ui.label(steps.join(" \u{b7} "));
                ui.horizontal(|ui| {
                    if ui.button(tr("Run")).clicked() {
                        run = Some(m.name.clone());
                    }
                    if ui.button(tr("Change")).clicked() {
                        edit = Some((m.name.clone(), m.commands.clone()));
                    }
                    if ui.button(tr("Remove")).clicked() {
                        remove = Some(m.name.clone());
                    }
                });
                ui.end_row();
            }
        });
        if let Some(name) = run {
            self.run(e, "macro.run", json!({"name": name}));
        }
        if let Some(name) = remove {
            self.run(e, "macro.remove", json!({"name": name}));
        }
        if let Some(draft) = edit {
            self.macro_draft = draft;
        }
        ui.add_space(8.0);
        ui.label(RichText::new(tr("New or changed macro")).strong());
        let (name, commands) = &mut self.macro_draft;
        ui.horizontal(|ui| {
            let label = ui.label(tr("Name"));
            ui.add(egui::TextEdit::singleline(name).desired_width(160.0).hint_text("LIGHTS_UP")).labelled_by(label.id);
            *name =
                name.to_ascii_uppercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(32).collect();
        });
        let mut drop_step = None;
        for (i, c) in commands.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}. {}", i + 1, label_of(c)));
                if ui.small_button(tr("Remove")).clicked() {
                    drop_step = Some(i);
                }
            });
        }
        if let Some(i) = drop_step {
            commands.remove(i);
        }
        ui.horizontal(|ui| {
            let label = ui.label(tr("Add a command"));
            let mut choices: Vec<(&'static str, &'static str)> = actcraft_engine::registry()
                .iter()
                .filter(|c| actcraft_engine::remote::runnable(c.spec.id))
                .map(|c| (c.spec.id, tr(c.spec.label)))
                .collect();
            choices.sort_by(|a, b| a.1.cmp(b.1));
            egui::ComboBox::from_id_salt("macro-command")
                .width(260.0)
                .selected_text(tr("Choose a command"))
                .show_ui(ui, |ui| {
                    for (id, label) in &choices {
                        if ui.selectable_label(false, *label).clicked() && commands.len() < 32 {
                            commands.push((*id).to_owned());
                        }
                    }
                })
                .response
                .labelled_by(label.id);
        });
        let ready = actcraft_show::Macro::valid_name(&self.macro_draft.0);
        if ui.add_enabled(ready, egui::Button::new(tr("Save macro"))).clicked() {
            let (name, commands) = std::mem::take(&mut self.macro_draft);
            self.run(e, "macro.set", json!({"name": name, "commands": commands}));
        }
    }

    /// OSC: whether ActCraft listens, on which port, and whether other computers may send.
    fn osc_settings(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let mut on = self.platform.osc_listening.is_some();
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= ui.checkbox(&mut on, tr("Listen for OSC")).changed();
            let label = ui.label(tr("Port"));
            let mut port = self.platform.osc_port;
            let r = ui.add(egui::DragValue::new(&mut port).range(1024..=65535).speed(1.0)).labelled_by(label.id);
            self.platform.osc_port = port;
            // While dragging, only once it is let go.
            changed |= on && ((r.changed() && !r.dragged()) || r.drag_stopped());
            changed |= ui
                .checkbox(&mut self.platform.osc_network, tr("From other computers too"))
                .on_hover_text(tr("Anyone on the network can then run commands in ActCraft"))
                .changed()
                && on;
        });
        let help = match &self.platform.osc_listening {
            Some(address) => {
                tr("Listening on {address}: send /actcraft/<command>, /actcraft/macro/<NAME> or /actcraft/pad/<n>")
                    .replace("{address}", address)
            }
            None => {
                tr("A tablet or another program can send OSC messages to run commands, macros and pads.").to_owned()
            }
        };
        ui.label(RichText::new(help).color(t.text_dim));
        if changed {
            self.osc_request = Some(on.then_some((self.platform.osc_port, self.platform.osc_network)));
        }
    }

    /// Remote actions: the MIDI input a controller is on, and what its messages set off.
    fn remote_settings(&mut self, ui: &mut Ui, e: &mut Engine) {
        let t = self.tokens;
        section_title(ui, tr("Remote actions"), Topic::RemoteActions);
        ui.label(
            RichText::new(tr("A foot switch, a pad or a key on a MIDI controller sets off a command."))
                .color(t.text_dim),
        );
        ui.horizontal(|ui| {
            let none = tr("None");
            let current = self.platform.midi_input.clone().unwrap_or_else(|| none.to_owned());
            let label = ui.label(tr("Listen to"));
            egui::ComboBox::from_id_salt("midi-input")
                .width(300.0)
                .selected_text(current)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(self.platform.midi_input.is_none(), none).clicked() {
                        self.midi_input_request = Some(None);
                    }
                    for name in self.platform.midi_inputs.clone() {
                        let selected = self.platform.midi_input.as_deref() == Some(name.as_str());
                        if ui.selectable_label(selected, &name).clicked() {
                            self.midi_input_request = Some(Some(name));
                        }
                    }
                })
                .response
                .labelled_by(label.id);
        });
        self.osc_settings(ui);
        // The actions there are.
        let actions = e.show.remote.clone();
        let mut remove = None;
        egui::Grid::new("remote-actions").num_columns(3).striped(true).show(ui, |ui| {
            for (i, a) in actions.iter().enumerate() {
                ui.label(trigger_text(&a.trigger));
                ui.label(aim_words(&a.command, &a.target, a.cue));
                let r = ui.button(tr("Remove"));
                // Named by its trigger, so the buttons of a long list differ for a screen reader.
                let name = format!("{} ({})", tr("Remove"), trigger_text(&a.trigger));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                if r.clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = remove {
            self.run(e, "remote.remove", json!({"action": i}));
        }
        // A new one: its trigger, learnt from the controller or set by hand, and its command.
        ui.add_space(6.0);
        let d = &mut self.remote_draft;
        ui.horizontal_wrapped(|ui| {
            let learn = if d.learning { tr("Waiting for the controller\u{2026}") } else { tr("Learn") };
            if ui
                .selectable_label(d.learning, learn)
                .on_hover_text(tr("Press the switch, pad or key to use; its message fills in the fields"))
                .clicked()
            {
                d.learning = !d.learning;
            }
            let label = ui.label(tr("Message"));
            egui::ComboBox::from_id_salt("remote-kind")
                .selected_text(kind_text(d.kind))
                .show_ui(ui, |ui| {
                    for k in [RemoteKind::Note, RemoteKind::Cc, RemoteKind::Program] {
                        ui.selectable_value(&mut d.kind, k, kind_text(k));
                    }
                })
                .response
                .labelled_by(label.id);
            let label = ui.label(tr("Number"));
            ui.add(egui::DragValue::new(&mut d.number).range(0..=127)).labelled_by(label.id);
            let label = ui.label(tr("Channel"));
            let any = tr("any");
            ui.add(
                egui::DragValue::new(&mut d.channel)
                    .range(0..=16)
                    .custom_formatter(move |v, _| if v < 0.5 { any.to_owned() } else { format!("{v:.0}") }),
            )
            .labelled_by(label.id)
            .on_hover_text(tr("0 answers on every channel"));
        });
        let labels = AimLabels { salt: "remote", runs: tr("Runs"), acts_on: tr("Acts on"), cue: tr("Cue") };
        ui.horizontal_wrapped(|ui| self.remote_draft.aim.ui(ui, e, &labels));
        if ui.add_enabled(self.remote_draft.aim.ready(e), egui::Button::new(tr("Add remote action"))).clicked() {
            let d = &self.remote_draft;
            let mut prm = json!({"kind": kind_id(d.kind), "number": d.number});
            if d.channel > 0 {
                prm["channel"] = json!(d.channel);
            }
            d.aim.put_into(&mut prm);
            self.remote_draft.learning = false;
            self.run(e, "remote.add", prm);
        }
    }

    fn playback_settings(&mut self, ui: &mut Ui, e: &mut Engine) {
        let mut xf = e.show.transitions.crossfade;
        ui.horizontal(|ui| {
            ui.label(tr("Crossfade when changing songs during playback"));
            if ui.add(egui::DragValue::new(&mut xf).range(0.0..=30.0).speed(0.1).suffix(" s")).changed() {
                let _ = e.run("transport.set_crossfade", &json!({"seconds": xf}));
            }
        });
        let mut guard = e.play_guard_ms;
        ui.horizontal(|ui| {
            ui.label(tr("Ignore a second Play/Stop within"));
            if ui.add(egui::DragValue::new(&mut guard).range(0..=5000).speed(10.0).suffix(" ms")).changed() {
                let _ = e.run("transport.set_play_guard", &json!({"ms": guard}));
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("Double-click on a song"));
            let options = [
                (DoubleTap::Load, "load", tr("loads it")),
                (DoubleTap::PlayNext, "play_next", tr("plays it next")),
                (DoubleTap::AddToQueue, "add_to_queue", tr("adds it to the queue")),
                (DoubleTap::Ignore, "ignore", tr("does nothing")),
            ];
            let current = options.iter().find(|o| o.0 == e.double_tap).map_or("", |o| o.2);
            egui::ComboBox::from_id_salt("double-tap").selected_text(current).show_ui(ui, |ui| {
                for (mode, key, label) in options {
                    if ui.selectable_label(e.double_tap == mode, label).clicked() {
                        let _ = e.run("queue.set_double_tap", &json!({"mode": key}));
                    }
                }
            });
        });
    }

    fn library_settings(&mut self, ui: &mut Ui, e: &mut Engine) {
        ui.label(RichText::new(tr("Song details from file names")).strong());
        ui.label(RichText::new(tr("When you add audio files, their names are read with this pattern. Use %title%, %artist%, %key%, %bpm%, %year% and %ignore%.")).color(self.tokens.text_dim));
        let current = e.filename_format.clone();
        if let Some(v) = edit_text(ui, tr("File name format"), egui::Id::unique("filename-format"), &current, 320.0) {
            let _ = e.run("library.set_filename_format", &json!({"format": v}));
        }
        ui.label(
            RichText::new(format!("{} \u{201c}Ana Ruiz - Night Drive.wav\u{201d}", tr("Example:")))
                .color(self.tokens.text_dim),
        );
    }
}

/// A controller button in words, by where it sits.
fn button_text(button: &str) -> &'static str {
    match button {
        "south" => tr("Bottom face button"),
        "east" => tr("Right face button"),
        "north" => tr("Top face button"),
        "west" => tr("Left face button"),
        "left_bumper" => tr("Left shoulder button"),
        "left_trigger" => tr("Left trigger"),
        "right_bumper" => tr("Right shoulder button"),
        "right_trigger" => tr("Right trigger"),
        "select" => tr("Select"),
        "start" => tr("Start"),
        "mode" => tr("Home button"),
        "left_stick" => tr("Left stick pressed"),
        "right_stick" => tr("Right stick pressed"),
        "dpad_up" => tr("Direction pad up"),
        "dpad_down" => tr("Direction pad down"),
        "dpad_left" => tr("Direction pad left"),
        "dpad_right" => tr("Direction pad right"),
        _ => tr("Button"),
    }
}

/// A stick direction or trigger in words.
fn axis_text(axis: &str) -> &'static str {
    match axis {
        "left_trigger" => tr("Left trigger"),
        "right_trigger" => tr("Right trigger"),
        "left_x" => tr("Left stick, left and right"),
        "left_y" => tr("Left stick, up and down"),
        "right_x" => tr("Right stick, left and right"),
        "right_y" => tr("Right stick, up and down"),
        _ => tr("Stick or trigger"),
    }
}

impl ActCraftApp {
    /// Settings > Band: letting band members follow this computer, or following another one.
    fn band_settings(&mut self, ui: &mut Ui) {
        use crate::BandRequest;
        let t = self.tokens;
        let mut ask = None;
        ui.label(RichText::new(tr("Band link")).strong());
        ui.label(
            RichText::new(tr(
                "Other ActCraft computers on this network can follow this one: the same song, playing and stopping with it. Each plays its own copy of the songs; if this one stops answering, they keep playing.",
            ))
            .color(t.text_dim),
        );
        let mut hosting = self.platform.band_hosting.is_some();
        if ui.checkbox(&mut hosting, tr("Let band members follow this computer")).changed() {
            ask = Some(BandRequest::Host(hosting));
        }
        if let Some((addr, code, followers)) = &self.platform.band_hosting {
            ui.label(
                RichText::new(
                    tr("Code for a new follower: {code} \u{b7} listening on {address} \u{b7} following: {n}")
                        .replace("{code}", code)
                        .replace("{address}", addr)
                        .replace("{n}", &followers.to_string()),
                )
                .strong(),
            );
        }
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Follow another computer")).strong());
        if let Some((host, connected)) = &self.platform.band_following {
            ui.horizontal_wrapped(|ui| {
                let state = if *connected {
                    tr("Following {host}").replace("{host}", host)
                } else {
                    tr("{host} is not answering; playing on, trying again").replace("{host}", host)
                };
                ui.label(RichText::new(state).color(if *connected { t.text } else { t.warning }));
                if ui.button(tr("Stop following")).clicked() {
                    ask = Some(BandRequest::Unfollow);
                }
            });
        } else {
            let d = &mut self.band_draft;
            ui.horizontal_wrapped(|ui| {
                let label = ui.label(tr("Host address"));
                ui.add(egui::TextEdit::singleline(&mut d.0).hint_text("192.168.1.20").desired_width(140.0))
                    .labelled_by(label.id);
                let label = ui.label(tr("Code"));
                ui.add(egui::TextEdit::singleline(&mut d.1).desired_width(80.0))
                    .labelled_by(label.id)
                    .on_hover_text(tr("The code the other computer shows; empty when paired before"));
                if ui.add_enabled(!d.0.trim().is_empty(), egui::Button::new(tr("Follow"))).clicked() {
                    ask = Some(BandRequest::Follow(d.0.trim().to_owned(), d.1.trim().to_owned()));
                }
            });
        }
        ui.add_space(8.0);
        section_title(ui, tr("Sheets in the browser"), Topic::SheetsInBrowser);
        ui.label(
            RichText::new(tr(
                "Musicians open a page on a tablet or laptop on this network, sign in with the code, pick their name and see the sheet made for them for the song that plays, turning pages as it goes.",
            ))
            .color(t.text_dim),
        );
        let mut sheets = self.platform.sheets_web.is_some();
        if ui.checkbox(&mut sheets, tr("Let musicians see their sheets in a browser")).changed() {
            ask = Some(BandRequest::Sheets(sheets));
        }
        if let Some((address, code, open)) = &self.platform.sheets_web {
            ui.label(
                RichText::new(
                    tr("Open {address} \u{b7} code: {code} \u{b7} pages open: {n}")
                        .replace("{address}", address)
                        .replace("{code}", code)
                        .replace("{n}", &open.to_string()),
                )
                .strong(),
            );
        }
        if let Some(note) = &self.platform.band_note {
            ui.label(RichText::new(note).color(t.warning));
        }
        if ask.is_some() {
            self.band_request = ask;
        }
    }
}
