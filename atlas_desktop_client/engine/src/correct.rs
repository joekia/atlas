//! Headphone correction: the sound is evened out for the headphones it goes to.
//!
//! Joey, Dec 28, 2026: AirPods Max, AirPods Pro 3 and the DT 770 Pro X. It is off until it is chosen, and chosen for each
//! output on its own: a Scarlett cannot say what is plugged into it, so it is told once. While it is on nothing is
//! bit-perfect, and the readout says so. While it is off no sample is touched (`play::Feed`).
//!
//! The filters are AutoEq's (github.com/jaakkopasanen/AutoEq, MIT licence, Jaakko Pasanen), from oratory1990's measurements,
//! read on Dec 28, 2026:
//! - AirPods Max: `results/oratory1990/over-ear/Apple AirPods Max`.
//! - DT 770 Pro X: the measurement of its Limited Edition. A second one, Kuulokenurkka's, says nearly the same. The plain
//!   one stands only in a proposal nobody took in (882), worked back from another equaliser, with 14.8 dB less treble.
//! - AirPods Pro 3: nobody's measurement is in there, and those of the first and the second are of other earphones. So there
//!   is none, rather than a wrong one.

#[cfg(feature = "navidrome")]
use std::collections::BTreeMap;
use std::f64::consts::PI;

#[cfg(feature = "navidrome")]
use serde_json::{Value as Json, json};

#[derive(Debug, Clone, Copy)]
enum Kind {
    Low,
    Peak,
    High,
}

/// One filter: what it does, around which frequency in Hz, by how many dB, and how narrow it is.
type Band = (Kind, f64, f64, f64);

pub struct Headphones {
    pub id: &'static str,
    pub name: &'static str,
    /// What an output of theirs has in its name, in small letters, when it says what it is.
    #[cfg_attr(not(feature = "navidrome"), allow(dead_code))]
    called: Option<&'static str>,
    /// How far all of it is turned down first, in dB, so that nothing is louder than the file and clips: AutoEq's own number
    /// and 0.2 more, for the rates it was not worked out at.
    down: f64,
    bands: [Band; BANDS],
}

const BANDS: usize = 10;

pub const LIST: [Headphones; 2] = [
    Headphones {
        id: "airpods-max",
        name: "AirPods Max",
        called: Some("airpods max"),
        down: -4.9,
        bands: [
            (Kind::Low, 105.0, -3.0, 0.70),
            (Kind::Peak, 7273.0, 3.6, 2.41),
            (Kind::Peak, 218.0, -2.9, 1.41),
            (Kind::Peak, 1031.0, -3.2, 0.99),
            (Kind::Peak, 3185.0, 3.1, 0.56),
            (Kind::High, 10000.0, -5.5, 0.70),
            (Kind::Peak, 9508.0, 2.7, 2.20),
            (Kind::Peak, 66.0, 0.6, 1.65),
            (Kind::Peak, 4045.0, 2.1, 5.82),
            (Kind::Peak, 4834.0, -1.8, 6.00),
        ],
    },
    Headphones {
        id: "dt-770-pro-x",
        name: "DT 770 Pro X",
        called: None,
        down: -6.2,
        bands: [
            (Kind::Low, 105.0, -3.7, 0.70),
            (Kind::Peak, 6299.0, -7.5, 1.45),
            (Kind::Peak, 255.0, 6.8, 1.74),
            (Kind::Peak, 145.0, -5.9, 2.39),
            (Kind::Peak, 3454.0, 6.3, 2.55),
            (Kind::High, 10000.0, -4.4, 0.70),
            (Kind::Peak, 83.0, 3.2, 2.91),
            (Kind::Peak, 2268.0, -2.1, 4.62),
            (Kind::Peak, 46.0, -1.0, 1.61),
            (Kind::Peak, 112.0, -1.9, 3.99),
        ],
    },
];

/// The headphones with this number: 0 is none, and the first of the list is 1. It is what a queue is told (`play::Feed`).
pub fn numbered(number: u32) -> Option<&'static Headphones> {
    LIST.get((number as usize).checked_sub(1)?)
}

/// One filter at one rate: `b0, b1, b2, a1, a2`, after the "Audio EQ Cookbook" of Robert Bristow-Johnson, as AutoEq's are.
type Sums = [f64; 5];

fn sums((kind, hz, db, q): Band, rate: f64) -> Sums {
    let a = 10f64.powf(db / 40.0);
    let (sin, cos) = (2.0 * PI * hz / rate).sin_cos();
    let alpha = sin / (2.0 * q);
    let side = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = match kind {
        Kind::Peak => (1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a),
        Kind::Low => (
            a * ((a + 1.0) - (a - 1.0) * cos + side),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
            a * ((a + 1.0) - (a - 1.0) * cos - side),
            (a + 1.0) + (a - 1.0) * cos + side,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos),
            (a + 1.0) + (a - 1.0) * cos - side,
        ),
        Kind::High => (
            a * ((a + 1.0) + (a - 1.0) * cos + side),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
            a * ((a + 1.0) + (a - 1.0) * cos - side),
            (a + 1.0) - (a - 1.0) * cos + side,
            2.0 * ((a - 1.0) - (a + 1.0) * cos),
            (a + 1.0) - (a - 1.0) * cos - side,
        ),
    };
    [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
}

/// In how many samples of a channel it comes in or goes out, so that a switch makes no click.
const RAMP: f64 = 1.0 / 4096.0;

/// The filters of one queue to a device. Everything is worked out and set aside when the queue is made: on the device's side
/// nothing is asked of the system.
pub struct Filters {
    channels: usize,
    /// For each of the list: its filters at the queue's rate, and what everything is turned down by.
    ready: [([Sums; BANDS], f64); LIST.len()],
    /// What each filter remembers of each channel.
    past: Vec<[[f64; 2]; BANDS]>,
    /// The channel the next sample is of.
    at: usize,
    /// Which of the list is heard, by its number, and how much of it: 0 is the file as it is, and 1 all of it.
    on: u32,
    share: f64,
}

impl Filters {
    pub fn new(rate: u32, channels: u16) -> Filters {
        let channels = usize::from(channels.max(1));
        let ready = LIST.each_ref().map(|one| (one.bands.map(|band| sums(band, f64::from(rate))), 10f64.powf(one.down / 20.0)));
        Filters { channels, ready, past: vec![[[0.0; 2]; BANDS]; channels], at: 0, on: 0, share: 0.0 }
    }

    /// True when a sample is to go through here. If not it is left exactly as it is, and `skip` has to be told.
    pub fn works(&self, asked: u32) -> bool {
        self.on != 0 || numbered(asked).is_some()
    }

    /// Before the first sample: it begins with what is asked for, with nothing to come in from.
    pub fn begin(&mut self, asked: u32) {
        self.forget();
        self.on = if numbered(asked).is_some() { asked } else { 0 };
        self.share = f64::from(u8::from(self.on != 0));
    }

    /// The next samples come from another place in the song, and start with the first channel.
    pub fn forget(&mut self) {
        self.past.fill([[0.0; 2]; BANDS]);
        self.at = 0;
    }

    /// So many samples went by without being changed.
    pub fn skip(&mut self, samples: usize) {
        self.at = (self.at + samples) % self.channels;
    }

    /// The next sample. `asked` is the number of the headphones that are to be heard now, or 0.
    pub fn next(&mut self, sample: i32, asked: u32) -> i32 {
        let asked = if numbered(asked).is_some() { asked } else { 0 };
        if self.at == 0 {
            // Others only once the ones before have gone.
            if self.on == asked && self.on != 0 {
                self.share = (self.share + RAMP).min(1.0);
            } else if self.share > 0.0 {
                self.share = (self.share - RAMP).max(0.0);
            }
            if self.share == 0.0 && self.on != asked {
                self.on = asked;
                self.past.fill([[0.0; 2]; BANDS]);
            }
        }
        let channel = self.at;
        self.at = (self.at + 1) % self.channels;
        let Some((sums, down)) = (self.on as usize).checked_sub(1).and_then(|nth| self.ready.get(nth)) else { return sample };
        let plain = f64::from(sample);
        let mut value = plain * down;
        for ([b0, b1, b2, a1, a2], past) in sums.iter().zip(self.past[channel].iter_mut()) {
            let out = b0 * value + past[0];
            past[0] = b1 * value - a1 * out + past[1];
            past[1] = b2 * value - a2 * out;
            value = out;
        }
        // Past the end of an i32 it stays at the end.
        (plain + (value - plain) * self.share).round() as i32
    }
}

/// Which headphones stand for which output, by the output's name. Kept as `headphones.json`.
#[cfg(feature = "navidrome")]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen(BTreeMap<String, String>);

#[cfg(feature = "navidrome")]
impl Chosen {
    /// Nothing is chosen when the text says nothing that makes sense, and headphones nobody knows are left out.
    pub fn read(text: &str) -> Chosen {
        let kept: BTreeMap<String, String> = serde_json::from_str::<Json>(text).ok().and_then(|kept| serde_json::from_value(kept["outputs"].clone()).ok()).unwrap_or_default();
        Chosen(kept.into_iter().filter(|(_, id)| LIST.iter().any(|one| one.id == id)).collect())
    }

    pub fn text(&self) -> String {
        json!({"outputs": self.0}).to_string()
    }

    /// Chooses the headphones for an output, or none.
    pub fn pick(&mut self, output: &str, id: Option<&str>) -> Result<(), String> {
        match id {
            None => drop(self.0.remove(output)),
            Some(id) if LIST.iter().any(|one| one.id == id) => drop(self.0.insert(output.to_string(), id.to_string())),
            Some(id) => return Err(format!("ATLAS has no correction called {id}.")),
        }
        Ok(())
    }

    /// The number of the headphones for this output, or 0.
    pub fn number(&self, output: &str) -> u32 {
        let id = self.0.get(output);
        LIST.iter().position(|one| id.is_some_and(|id| one.id == id)).map_or(0, |nth| nth as u32 + 1)
    }

    /// What a page is told: `{output, on, can, said}`. `output` is where the engine plays to, or nothing. `on` is the id of
    /// what is chosen for it. `can` is one for each: `{id, name, fits}`, and `fits` is true when the output has their name.
    pub fn told(&self, output: Option<&str>) -> Json {
        let on = output.and_then(|output| numbered(self.number(output)));
        let small = output.unwrap_or_default().to_lowercase();
        let fits = |one: &Headphones| one.called.is_some_and(|called| small.contains(called));
        let said = match (output, on) {
            (None, _) => "There is no sound output to correct.".to_string(),
            (Some(output), Some(one)) => format!("{output} is corrected for the {}. That is not bit-perfect.", one.name),
            (Some(output), None) if small.contains("airpods pro") => format!("Nobody has published a measurement of the AirPods Pro 3 yet, so there is no correction for {output}."),
            (Some(output), None) if LIST.iter().any(fits) => format!("Off. There is a correction for {output}."),
            (Some(output), None) if small.contains("speaker") => format!("Off. It is for headphones, and the sound goes to {output} now."),
            (Some(output), None) => format!("Off. Choose the headphones that are plugged into {output}."),
        };
        let can: Vec<Json> = LIST.iter().map(|one| json!({"id": one.id, "name": one.name, "fits": fits(one)})).collect();
        json!({"output": output, "on": on.map(|one| one.id), "can": can, "said": said})
    }
}

/// The output that headphones are chosen for: the one the sound goes to. The page may name the one before it, when others were
/// put on since it was drawn.
pub fn output_for(named: Option<String>, now: Option<String>) -> Result<String, String> {
    match (named, now) {
        (Some(named), Some(now)) if named != now => Err(format!("The sound goes to {now} now, so nothing was changed. Choose again.")),
        (named, now) => named.or(now).ok_or_else(|| "There is no sound output to correct.".to_string()),
    }
}

#[cfg(all(test, feature = "navidrome"))]
mod tests {
    use super::*;

    #[test]
    fn headphones_are_chosen_only_for_the_output_that_plays() {
        let some = |name: &str| Some(name.to_string());
        assert_eq!(output_for(some("Scarlett Solo"), some("Scarlett Solo")), Ok("Scarlett Solo".to_string()));
        assert_eq!(output_for(None, some("Scarlett Solo")), Ok("Scarlett Solo".to_string()));
        assert_eq!(output_for(some("Scarlett Solo"), None), Ok("Scarlett Solo".to_string()), "the system does not say where it goes");
        assert_eq!(output_for(some("Scarlett Solo"), some("AirPods Max")), Err("The sound goes to AirPods Max now, so nothing was changed. Choose again.".to_string()));
        assert!(output_for(None, None).is_err());
    }

    const RATES: [u32; 6] = [44100, 48000, 88200, 96000, 176400, 192000];

    /// How loud a tone comes out, in dB, measured by sending it through.
    fn measured(number: u32, rate: u32, hz: f64) -> f64 {
        let mut filters = Filters::new(rate, 1);
        filters.begin(number);
        let loud = f64::from(1 << 28);
        let (mut into, mut out) = (0.0, 0.0);
        for at in 0..rate {
            let sample = (loud * (2.0 * PI * hz * f64::from(at) / f64::from(rate)).sin()) as i32;
            let went = filters.next(sample, number);
            if at > rate / 2 {
                into += f64::from(sample).powi(2);
                out += f64::from(went).powi(2);
            }
        }
        10.0 * (out / into).log10()
    }

    /// The same worked out from the filters.
    fn expected(number: u32, rate: u32, hz: f64) -> f64 {
        let one = numbered(number).unwrap();
        let (sin, cos) = (2.0 * PI * hz / f64::from(rate)).sin_cos();
        let (sin2, cos2) = (2.0 * sin * cos, cos * cos - sin * sin);
        let size = |c0: f64, c1: f64, c2: f64| (c0 + c1 * cos + c2 * cos2).powi(2) + (c1 * sin + c2 * sin2).powi(2);
        one.down + one.bands.iter().map(|band| sums(*band, f64::from(rate))).map(|[b0, b1, b2, a1, a2]| 10.0 * (size(b0, b1, b2) / size(1.0, a1, a2)).log10()).sum::<f64>()
    }

    #[test]
    fn a_tone_comes_out_as_loud_as_the_filters_say() {
        for number in 1..=LIST.len() as u32 {
            for rate in [44100, 96000] {
                for hz in [50.0, 250.0, 1000.0, 3400.0, 6300.0, 12000.0] {
                    let (is, should) = (measured(number, rate, hz), expected(number, rate, hz));
                    assert!((is - should).abs() < 0.05, "{number} at {rate}, {hz} Hz: {is} for {should}");
                }
            }
        }
    }

    #[test]
    fn it_does_what_the_measurements_ask_for() {
        // Against a tone in the middle: the Beyerdynamic's sharp treble goes down, and the dip at 250 Hz comes up.
        let to = |hz| expected(2, 48000, hz) - expected(2, 48000, 1000.0);
        assert!((-10.0..-5.0).contains(&to(6300.0)), "{}", to(6300.0));
        assert!((3.0..8.0).contains(&to(260.0)), "{}", to(260.0));
    }

    #[test]
    fn nothing_is_louder_than_the_file() {
        for number in 1..=LIST.len() as u32 {
            for rate in RATES {
                let most = (0..2000).map(|nth| 20.0 * 1000f64.powf(f64::from(nth) / 2000.0)).map(|hz| expected(number, rate, hz)).fold(f64::MIN, f64::max);
                assert!(most <= 0.0, "{number} at {rate}: {most} dB");
            }
        }
    }

    #[test]
    fn a_switch_comes_in_slowly_and_goes_out_to_the_very_samples() {
        let mut filters = Filters::new(48000, 2);
        filters.begin(0);
        assert!(!filters.works(0) && filters.works(1));
        let steady = 1 << 28;
        let mut last = [steady; 2];
        for at in 0..60_000 {
            // On, over to the others, and off.
            let asked = match at { ..20_000 => 1, 20_000..40_000 => 2, _ => 0 };
            let out = filters.next(steady, asked);
            assert!((out - last[at % 2]).abs() < steady / 200, "a step at {at}");
            last[at % 2] = out;
        }
        assert_eq!(last, [steady; 2]);
        assert!(!filters.works(0), "and is out of the way again");
    }

    #[test]
    fn each_channel_has_its_own() {
        let mut filters = Filters::new(48000, 2);
        filters.begin(1);
        for at in 0..2000 {
            let left = if at % 7 < 3 { 1 << 27 } else { -(1 << 27) };
            filters.next(left, 1);
            assert_eq!(filters.next(0, 1), 0, "what the left has is not heard on the right");
        }
    }

    #[test]
    fn a_choice_is_kept_for_its_output() {
        let mut chosen = Chosen::default();
        assert_eq!(chosen.number("Scarlett Solo"), 0);
        chosen.pick("Scarlett Solo", Some("dt-770-pro-x")).unwrap();
        assert!(chosen.pick("Scarlett Solo", Some("hd-600")).is_err());
        let again = Chosen::read(&chosen.text());
        assert_eq!((again.number("Scarlett Solo"), again.number("MacBook Pro Speakers")), (2, 0));
        chosen.pick("Scarlett Solo", None).unwrap();
        assert_eq!(chosen, Chosen::default());
        assert_eq!(Chosen::read("{\"outputs\":{\"a\":\"nobody\"}}"), Chosen::default());
        assert_eq!(Chosen::read("rubbish"), Chosen::default());
    }

    #[test]
    fn a_page_is_told_what_fits() {
        let mut chosen = Chosen::default();
        let told = chosen.told(Some("Joey\u{2019}s AirPods Max"));
        assert_eq!((&told["on"], &told["can"][0]["fits"], &told["can"][1]["fits"]), (&Json::Null, &json!(true), &json!(false)));
        assert!(chosen.told(Some("Joey\u{2019}s AirPods Pro"))["said"].as_str().unwrap().contains("no correction"));
        assert_eq!(chosen.told(Some("MacBook Pro Speakers"))["said"], "Off. It is for headphones, and the sound goes to MacBook Pro Speakers now.");
        chosen.pick("Scarlett Solo", Some("dt-770-pro-x")).unwrap();
        let told = chosen.told(Some("Scarlett Solo"));
        assert_eq!((told["on"].as_str(), told["said"].as_str()), (Some("dt-770-pro-x"), Some("Scarlett Solo is corrected for the DT 770 Pro X. That is not bit-perfect.")));
        assert_eq!(chosen.told(None)["output"], Json::Null);
    }
}
