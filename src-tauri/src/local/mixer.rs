//! Mic level: how loud OBS' mic, its desktop audio and one more source
//! are, as OBS' own mixer shows them.
//!
//! OBS sends its levels, numbers and never sound, twenty times a second to
//! whoever asks. They are measured and dropped at once: nothing is kept,
//! and no source's name is logged. It is only asked while a Mic level can
//! be seen, on this PC, through `kaleo_core::online::obs`.
//! <https://github.com/obsproject/obs-websocket/blob/master/docs/generated/protocol.md>

#![cfg_attr(not(windows), allow(dead_code))]

use kaleo_core::online::obs::Ask;
use kaleo_core::outside;
use serde_json::{Value, json};

/// obs-websocket's `EventSubscription::InputVolumeMeters` and `Inputs`.
const EVENTS: u32 = (1 << 16) | (1 << 3);

/// The quiet end of OBS' own meters. The loud end is 0.
const FLOOR: f64 = -60.0;
/// OBS' levels in a step: ten steps a second.
const LEVELS: u32 = 2;
/// Steps a figure stands: half a second, so it can be read.
const FIGURE: u32 = 5;
/// Where a source clips, about -0.1 dB: the highest a 16-bit mic gets is a
/// little under 1.
const LOUDEST: f64 = 0.99;
/// Steps a clip is told of: five seconds.
const CLIP: u32 = 50;

/// One source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// Its name in OBS.
    pub name: String,
    pub muted: bool,
    /// The loudest of the last half second, -60 to 0.
    pub db: i8,
    /// How far its meter goes, 0 to 100.
    pub lit: u8,
    /// It was as loud as OBS goes in the last seconds.
    pub clips: bool,
}

/// What the widget draws.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mix {
    pub mic: Option<Source>,
    pub desktop: Option<Source>,
    /// The first in OBS' list of the others with sound.
    pub other: Option<Source>,
}

/// What an event of OBS' asks for.
#[derive(Debug, PartialEq, Eq)]
enum Heard {
    Nothing,
    /// The sources are others now: they have to be asked for.
    Sources,
    Step(Mix),
}

#[derive(Debug, Default)]
struct Meter {
    name: String,
    muted: bool,
    /// The loudest in this step, and in this half second, 0 to 1.
    step: f64,
    half: f64,
    db: f64,
    lit: f64,
    clips: u32,
}

impl Meter {
    fn new(name: String) -> Self {
        Self {
            name,
            db: FLOOR,
            ..Self::default()
        }
    }

    fn close(&mut self, figure: bool) {
        let step = std::mem::take(&mut self.step);
        self.clips = if step >= LOUDEST {
            CLIP
        } else {
            self.clips.saturating_sub(1)
        };
        self.half = self.half.max(step);
        self.lit = (decibels(step) - FLOOR) / -FLOOR * 100.0;
        if figure {
            self.db = decibels(std::mem::take(&mut self.half));
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "-60 to 0, and 0 to 100"
    )]
    fn source(&self) -> Source {
        Source {
            name: self.name.clone(),
            muted: self.muted,
            db: self.db.round() as i8,
            lit: if self.muted {
                0
            } else {
                self.lit.round() as u8
            },
            clips: !self.muted && self.clips > 0,
        }
    }
}

/// OBS' scale: 1 is 0 dB.
fn decibels(level: f64) -> f64 {
    if level > 0.0 {
        (20.0 * level.log10()).clamp(FLOOR, 0.0)
    } else {
        FLOOR
    }
}

/// OBS' sources, as far as the widget shows them.
#[derive(Debug, Default)]
struct Mixer {
    mic: Option<Meter>,
    desktop: Option<Meter>,
    other: Option<Meter>,
    /// The names OBS last sent levels for.
    sounding: Vec<String>,
    levels: u32,
    steps: u32,
}

impl Mixer {
    fn meters(&mut self) -> impl Iterator<Item = &mut Meter> {
        [&mut self.mic, &mut self.desktop, &mut self.other]
            .into_iter()
            .flatten()
    }

    /// Picks the sources from OBS' answers to [`sources_asks`]. One that
    /// was shown before goes on where it was.
    fn pick(&mut self, answers: &[Option<Value>]) {
        let (mic, desktop, other) = picks(answers, &self.sounding);
        let mut had: Vec<Meter> = [self.mic.take(), self.desktop.take(), self.other.take()]
            .into_iter()
            .flatten()
            .collect();
        let mut meter = |name: Option<String>| {
            let name = outside::words(name?);
            let at = had.iter().position(|meter| meter.name == name);
            Some(at.map_or_else(|| Meter::new(name), |at| had.swap_remove(at)))
        };
        self.mic = meter(mic);
        self.desktop = meter(desktop);
        self.other = meter(other);
    }

    fn mute_asks(&mut self) -> Vec<Ask> {
        self.meters()
            .map(|meter| ("GetInputMute", json!({ "inputName": meter.name })))
            .collect()
    }

    fn mutes(&mut self, answers: &[Option<Value>]) {
        for (meter, answer) in self.meters().zip(answers) {
            meter.muted = answer
                .as_ref()
                .is_some_and(|answer| answer["inputMuted"] == true);
        }
    }

    fn hear(&mut self, kind: &str, data: &Value) -> Heard {
        match kind {
            "InputVolumeMeters" => self.levels(data),
            "InputMuteStateChanged" => {
                for meter in self.meters() {
                    if data["inputName"] == meter.name.as_str() {
                        meter.muted = data["inputMuted"] == true;
                    }
                }
                Heard::Nothing
            }
            "InputCreated" | "InputRemoved" | "InputNameChanged" => Heard::Sources,
            _ => Heard::Nothing,
        }
    }

    fn levels(&mut self, data: &Value) -> Heard {
        let inputs = data["inputs"].as_array().map_or(&[][..], Vec::as_slice);
        let named = |input: &Value| input["inputName"].as_str().map(str::to_owned);
        if !self.sounding.iter().map(String::as_str).eq(inputs
            .iter()
            .filter_map(|input| input["inputName"].as_str()))
        {
            self.sounding = inputs.iter().filter_map(named).collect();
            return Heard::Sources;
        }
        for meter in self.meters() {
            let input = inputs
                .iter()
                .find(|input| input["inputName"] == meter.name.as_str());
            if let Some(input) = input {
                meter.step = meter.step.max(peak(input));
            }
        }
        self.levels += 1;
        if !self.levels.is_multiple_of(LEVELS) {
            return Heard::Nothing;
        }
        self.steps = self.steps.wrapping_add(1);
        let figure = self.steps.is_multiple_of(FIGURE);
        for meter in self.meters() {
            meter.close(figure);
        }
        Heard::Step(Mix {
            mic: self.mic.as_ref().map(Meter::source),
            desktop: self.desktop.as_ref().map(Meter::source),
            other: self.other.as_ref().map(Meter::source),
        })
    }
}

/// The loudest channel. OBS sends each one's average, its peak with the
/// volume and mute counted in, and its peak without.
fn peak(input: &Value) -> f64 {
    input["inputLevelsMul"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|channel| channel[1].as_f64())
        .fold(0.0, f64::max)
}

fn sources_asks() -> [Ask; 2] {
    [
        ("GetSpecialInputs", Value::Null),
        ("GetInputList", Value::Null),
    ]
}

type Names = (Option<String>, Option<String>, Option<String>);

/// The mic and the desktop audio from OBS' audio settings, or else the
/// first of that kind in the scene that is on (or in any, when none is);
/// then the first other that sounds.
fn picks(answers: &[Option<Value>], sounding: &[String]) -> Names {
    let at = |index: usize| answers.get(index).and_then(Option::as_ref);
    let special = |names: &[&str]| {
        names
            .iter()
            .find_map(|name| at(0)?[name].as_str().filter(|input| !input.is_empty()))
    };
    let list: Vec<(&str, &str)> = at(1)
        .and_then(|answer| answer["inputs"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|input| {
            let kind = input["unversionedInputKind"]
                .as_str()
                .or_else(|| input["inputKind"].as_str())?;
            Some((input["inputName"].as_str()?, kind))
        })
        .collect();
    let sounds = |name: &str| sounding.iter().any(|sound| sound == name);
    let of_kind = |wanted: &str| {
        let all = || {
            list.iter()
                .filter(|(_, kind)| *kind == wanted)
                .map(|(name, _)| *name)
        };
        all().find(|name| sounds(name)).or_else(|| all().next())
    };
    let mic =
        special(&["mic1", "mic2", "mic3", "mic4"]).or_else(|| of_kind("wasapi_input_capture"));
    let desktop = special(&["desktop1", "desktop2"]).or_else(|| of_kind("wasapi_output_capture"));
    let other = list
        .iter()
        .map(|(name, _)| *name)
        .find(|name| Some(*name) != mic && Some(*name) != desktop && sounds(name));
    let own = |name: Option<&str>| name.map(str::to_owned);
    (own(mic), own(desktop), own(other))
}

#[cfg(windows)]
pub use follow::{leave, mute, watch};

#[cfg(windows)]
mod follow {
    use std::time::Duration;

    use kaleo_core::online::obs::{Link, Trouble};
    use kaleo_core::online::obs_service::Obs;
    use serde_json::json;
    use tauri::AppHandle;
    use tauri_specta::Event;
    use tracing::{debug, info, warn};

    use super::super::pages::Pages;
    use super::{EVENTS, Heard, Mix, Mixer, sources_asks};

    /// How long after OBS wasn't there it is tried again, in rests.
    const AGAIN: u32 = 20;
    const REST: Duration = Duration::from_millis(500);

    static PAGES: Pages = Pages::new();

    /// The window `label` can see a Mic level, for the next few seconds.
    pub fn watch(app: &AppHandle, label: String) {
        let app = app.clone();
        PAGES.watch(label, "mic-level", move || run(&app));
    }

    /// The window `label` can't see one any more: OBS is let go of within a
    /// tenth of a second, unless another window can.
    pub fn leave(label: &str) {
        PAGES.leave(label);
    }

    /// Mutes a source in OBS, or lets it be heard; whether OBS did it. Only
    /// for the user's own press.
    pub fn mute(app: AppHandle, name: &str, muted: bool) -> bool {
        let Ok((mut link, _)) = crate::online::obs::handle(app).link_for(0) else {
            return false;
        };
        let ask = (
            "SetInputMute",
            json!({ "inputName": name, "inputMuted": muted }),
        );
        let done = link
            .ask(&[ask])
            .is_ok_and(|answers| answers.iter().all(Option::is_some));
        link.close();
        done
    }

    fn run(app: &AppHandle) {
        info!("mic level: listening");
        let obs = crate::online::obs::handle(app.clone());
        while !PAGES.over() {
            if let Ok((mut link, turn)) = obs.link_for(EVENTS) {
                let left = follow(app, obs, &mut link, turn);
                link.close();
                if left.is_ok() {
                    continue;
                }
            }
            tell(app, &PAGES.watching(), None);
            wait(app, obs);
        }
        let by = if PAGES.ran_out() {
            "its time ran out"
        } else {
            "the page said so"
        };
        debug!(by, "mic level: out of sight");
        info!("mic level: done");
    }

    /// Until it is worth trying again, or nobody watches.
    fn wait(app: &AppHandle, obs: &Obs) {
        let was = obs.account();
        for _ in 0..AGAIN {
            std::thread::sleep(REST);
            let labels = PAGES.watching();
            if labels.is_empty() {
                break;
            }
            if PAGES.asked_anew() {
                tell(app, &labels, None);
            }
            if obs.account() != was {
                break;
            }
        }
    }

    /// Tells what OBS sends, until nobody watches or OBS is set up anew;
    /// an error when OBS went away.
    fn follow(app: &AppHandle, obs: &Obs, link: &mut Link, turn: u32) -> Result<(), Trouble> {
        let mut mixer = Mixer::default();
        let mut told: Option<(Mix, Vec<String>)> = None;
        ask(&mut mixer, link)?;
        loop {
            let (kind, data) = link.next_event()?;
            match mixer.hear(&kind, &data) {
                Heard::Nothing => {}
                Heard::Sources => ask(&mut mixer, link)?,
                Heard::Step(mix) => {
                    let labels = PAGES.watching();
                    if labels.is_empty() || !obs.is_turn(turn) {
                        return Ok(());
                    }
                    // Silence is told once, and to a page that asks.
                    let now = (mix, labels);
                    if PAGES.asked_anew() || told.as_ref() != Some(&now) {
                        tell(app, &now.1, Some(&now.0));
                        told = Some(now);
                    }
                }
            }
        }
    }

    fn ask(mixer: &mut Mixer, link: &mut Link) -> Result<(), Trouble> {
        mixer.pick(&link.ask(&sources_asks())?);
        let mutes = mixer.mute_asks();
        if !mutes.is_empty() {
            mixer.mutes(&link.ask(&mutes)?);
        }
        Ok(())
    }

    fn tell(app: &AppHandle, labels: &[String], mix: Option<&Mix>) {
        for label in labels {
            let word = crate::ipc::MixChanged(mix.map(Into::into));
            if let Err(err) = word.emit_to(app, label.as_str()) {
                warn!(%err, label, "mic level: a window was not told");
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a failed test may panic")]
mod tests {
    use super::*;

    fn list(inputs: &[(&str, &str)]) -> Value {
        let inputs: Vec<Value> = inputs
            .iter()
            .map(|(name, kind)| json!({ "inputName": name, "inputKind": kind }))
            .collect();
        json!({ "inputs": inputs })
    }

    fn studio() -> [Option<Value>; 2] {
        [
            Some(json!({
                "desktop1": "Desktop audio", "desktop2": null,
                "mic1": "Studio mic", "mic2": null, "mic3": null, "mic4": null,
            })),
            Some(list(&[
                ("Camera", "dshow_input"),
                ("Music", "wasapi_process_output_capture"),
                ("Desktop audio", "wasapi_output_capture"),
                ("Studio mic", "wasapi_input_capture"),
            ])),
        ]
    }

    /// Levels as OBS sends them, two channels each.
    fn meters(levels: &[(&str, f64)]) -> Value {
        let inputs: Vec<Value> = levels
            .iter()
            .map(|(name, peak)| {
                json!({ "inputName": name, "inputLevelsMul": [
                    [peak / 2.0, peak / 2.0, 1.0], [peak / 2.0, peak, 1.0],
                ] })
            })
            .collect();
        json!({ "inputs": inputs })
    }

    /// A mixer that knows its sources, and the levels it was asked with.
    fn ready() -> Mixer {
        let mut mixer = Mixer::default();
        mixer.pick(&studio());
        assert_eq!(
            mixer.hear("InputVolumeMeters", &quiet()),
            Heard::Sources,
            "the names that sound are new"
        );
        mixer.pick(&studio());
        mixer
    }

    fn quiet() -> Value {
        meters(&[("Desktop audio", 0.0), ("Studio mic", 0.0), ("Music", 0.0)])
    }

    /// The last of `count` steps at these levels.
    fn after(mixer: &mut Mixer, levels: &Value, count: u32) -> Mix {
        let mut last = None;
        for _ in 0..count * LEVELS {
            if let Heard::Step(mix) = mixer.hear("InputVolumeMeters", levels) {
                last = Some(mix);
            }
        }
        last.unwrap_or_default()
    }

    #[test]
    fn shows_the_mic_the_desktop_and_the_first_other_that_sounds() {
        let sounding = ["Music".to_owned(), "Studio mic".to_owned()];
        let (mic, desktop, other) = picks(&studio(), &sounding);
        assert_eq!(mic.as_deref(), Some("Studio mic"));
        assert_eq!(desktop.as_deref(), Some("Desktop audio"));
        // Not the camera, which is first in the list but silent.
        assert_eq!(other.as_deref(), Some("Music"));
    }

    #[test]
    fn a_mic_that_is_only_in_a_scene_is_the_mic() {
        let answers = [
            Some(json!({ "desktop1": null, "mic1": null })),
            Some(list(&[
                ("Game", "game_capture"),
                ("Voice", "wasapi_input_capture"),
            ])),
        ];
        let sounding = ["Voice".to_owned()];
        assert_eq!(
            picks(&answers, &sounding),
            (Some("Voice".into()), None, None)
        );
        assert_eq!(picks(&[None, None], &sounding), (None, None, None));
        // A later OBS may put a version in the kind.
        let later = json!({ "inputs": [{
            "inputName": "Voice", "inputKind": "wasapi_input_capture_v2",
            "unversionedInputKind": "wasapi_input_capture",
        }] });
        let (mic, ..) = picks(&[None, Some(later)], &sounding);
        assert_eq!(mic.as_deref(), Some("Voice"));
    }

    #[test]
    fn the_mic_of_the_scene_that_is_on_is_the_mic() {
        let answers = [
            None,
            Some(list(&[
                ("Desk mic", "wasapi_input_capture"),
                ("Desk sound", "wasapi_output_capture"),
                ("Sofa mic", "wasapi_input_capture"),
                ("Sofa sound", "wasapi_output_capture"),
            ])),
        ];
        let on = |mic: &str, desktop: &str| (Some(mic.into()), Some(desktop.into()), None);
        let sofa = ["Sofa mic".to_owned(), "Sofa sound".to_owned()];
        assert_eq!(picks(&answers, &sofa), on("Sofa mic", "Sofa sound"));
        assert_eq!(picks(&answers, &[]), on("Desk mic", "Desk sound"));
    }

    #[test]
    fn levels_are_decibels_on_the_scale_of_obs() {
        let mut mixer = ready();
        // 0.251 is -12 dB, 0.1 is -20 and 0.0398 is -28: Figma's three.
        let levels = meters(&[
            ("Desktop audio", 0.1),
            ("Studio mic", 0.251),
            ("Music", 0.0398),
        ]);
        let mix = after(&mut mixer, &levels, FIGURE);
        let shown = |source: Option<Source>| source.map(|source| (source.db, source.lit));
        assert_eq!(shown(mix.mic), Some((-12, 80)));
        assert_eq!(shown(mix.desktop), Some((-20, 67)));
        assert_eq!(shown(mix.other), Some((-28, 53)));
        let silent = after(&mut mixer, &quiet(), 2 * FIGURE);
        assert_eq!(shown(silent.mic), Some((-60, 0)));
    }

    #[test]
    fn the_figure_is_the_loudest_of_its_half_second() {
        let mut mixer = ready();
        let loud = meters(&[
            ("Desktop audio", 0.0),
            ("Studio mic", 0.501),
            ("Music", 0.0),
        ]);
        after(&mut mixer, &loud, 1);
        let mix = after(&mut mixer, &quiet(), FIGURE - 1);
        let mic = mix.mic.unwrap();
        assert_eq!((mic.db, mic.lit), (-6, 0));
    }

    #[test]
    fn a_clip_is_told_of_for_five_seconds() {
        let mut mixer = ready();
        let clips = |mix: Mix| mix.mic.is_some_and(|mic| mic.clips);
        let loud = meters(&[
            ("Desktop audio", 0.0),
            ("Studio mic", 32_767.0 / 32_768.0),
            ("Music", 0.0),
        ]);
        assert!(clips(after(&mut mixer, &loud, 1)));
        assert!(clips(after(&mut mixer, &quiet(), CLIP - 1)));
        assert!(!clips(after(&mut mixer, &quiet(), 1)));
    }

    #[test]
    fn a_muted_mic_says_so_and_shows_no_level() {
        let mut mixer = ready();
        assert_eq!(mixer.mute_asks().len(), 3);
        mixer.mutes(&[Some(json!({ "inputMuted": true })), None, None]);
        let loud = meters(&[("Desktop audio", 0.0), ("Studio mic", 1.0), ("Music", 0.0)]);
        let mic = after(&mut mixer, &loud, 1).mic.unwrap();
        assert_eq!((mic.muted, mic.lit, mic.clips), (true, 0, false));
        let on = json!({ "inputName": "Studio mic", "inputMuted": false });
        assert_eq!(mixer.hear("InputMuteStateChanged", &on), Heard::Nothing);
        assert!(!after(&mut mixer, &loud, 1).mic.unwrap().muted);
    }

    #[test]
    fn a_renamed_or_new_source_is_asked_for() {
        let mut mixer = ready();
        for kind in ["InputCreated", "InputRemoved", "InputNameChanged"] {
            assert_eq!(mixer.hear(kind, &Value::Null), Heard::Sources);
        }
        assert_eq!(
            mixer.hear("InputVolumeChanged", &Value::Null),
            Heard::Nothing
        );
        // A source that starts to sound, as when the scene changes.
        let more = meters(&[("Camera", 0.1)]);
        assert_eq!(mixer.hear("InputVolumeMeters", &more), Heard::Sources);
        mixer.pick(&studio());
        assert_eq!(
            mixer.other.as_ref().map(|other| other.name.as_str()),
            Some("Camera")
        );
    }

    #[test]
    fn asks_for_nothing_but_levels_and_inputs() {
        assert_eq!(EVENTS, 65_544);
        let mut mixer = ready();
        let asked: Vec<&str> = sources_asks()
            .into_iter()
            .chain(mixer.mute_asks())
            .map(|(kind, _)| kind)
            .collect();
        assert_eq!(
            asked,
            [
                "GetSpecialInputs",
                "GetInputList",
                "GetInputMute",
                "GetInputMute",
                "GetInputMute"
            ]
        );
    }
}
