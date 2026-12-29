//! The graphics card's load, memory, heat and power, for the GPU and GPU
//! temperature widgets. The load and the memory are Windows' performance
//! counters, as Task Manager shows them; the rest is what the card's
//! driver tells Windows. It only reads, needs no admin rights, and does
//! nothing unless a widget asks. The last ten minutes stay in memory.

use std::collections::{HashMap, VecDeque};

/// How far back the charts go: the heat's, and the load's.
const TEN_MINUTES: i64 = 600_000;
const MINUTE: i64 = 60_000;
/// The heat's chart has a point for every ten seconds.
const STEP: i64 = 10_000;
/// Less than this is not worth a row, in percent.
const LEAST: f64 = 0.5;

/// The graphics card, now.
#[derive(Debug, Clone, PartialEq)]
pub struct Gpu {
    /// `GeForce RTX 3070`
    pub name: String,
    /// 0 to 100, the busiest of its engines.
    pub load: u8,
    /// The 3D engine's speed, in MHz.
    pub mhz: Option<u32>,
    /// Bytes in use, and all there are.
    pub used: u64,
    pub memory: u64,
    /// The card has no memory of its own and uses the PC's.
    pub shared: bool,
    pub heat: Heat,
    /// Of the most it may draw, 0 to 100.
    pub power: Option<u8>,
    /// Turns a minute.
    pub fan: Option<u32>,
    /// The load over the last minute and the heat over the last ten, oldest
    /// first.
    pub loads: Vec<(i64, u8)>,
    pub heats: Vec<(i64, u8)>,
    pub apps: Vec<App>,
}

/// In °C. None where the driver doesn't say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Heat {
    pub now: Option<u8>,
    /// Where the card starts to slow itself down.
    pub limit: Option<u8>,
    /// The PC has another card and this one is switched off meanwhile: it
    /// isn't asked, because that would wake it.
    pub resting: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    pub name: String,
    /// A PNG as a data address.
    pub icon: Option<String>,
    pub load: u8,
}

/// One counter of an engine: which program, which card and which engine.
/// The counters are called
/// `pid_1234_luid_0x00000000_0x0000D1B5_phys_0_eng_3_engtype_3D`.
fn engine(name: &str) -> Option<(u32, u64, &str)> {
    let (pid, rest) = name.strip_prefix("pid_")?.split_once("_luid_")?;
    let (card, engine) = card(rest)?;
    Some((pid.parse().ok()?, card, engine))
}

/// The card a counter's name begins with, and what comes after.
fn card(name: &str) -> Option<(u64, &str)> {
    let hex = |text: &str| u64::from_str_radix(text.strip_prefix("0x")?, 16).ok();
    let mut parts = name.splitn(3, '_');
    let (high, low) = (hex(parts.next()?)?, hex(parts.next()?)?);
    Some(((high << 32) | low, parts.next()?))
}

/// The busiest engine's load.
fn load(engines: &[(u32, &str, f64)]) -> f64 {
    let mut sums: HashMap<&str, f64> = HashMap::new();
    for (_, engine, load) in engines {
        *sums.entry(engine).or_default() += load;
    }
    sums.into_values().fold(0.0, f64::max).clamp(0.0, 100.0)
}

/// The busiest programs, by the engine each uses the most. `program` names
/// the program a process runs, or none if this app may not look.
fn busiest(
    engines: &[(u32, &str, f64)],
    most: usize,
    mut program: impl FnMut(u32) -> Option<String>,
) -> Vec<(String, f64)> {
    let mut names: HashMap<u32, Option<String>> = HashMap::new();
    let mut sums: HashMap<(String, &str), f64> = HashMap::new();
    for (pid, engine, load) in engines.iter().filter(|(_, _, load)| *load > 0.0) {
        let name = names.entry(*pid).or_insert_with(|| program(*pid));
        if let Some(name) = name {
            *sums.entry((name.clone(), engine)).or_default() += load;
        }
    }
    let mut programs: HashMap<String, f64> = HashMap::new();
    for ((name, _), load) in sums {
        let kept = programs.entry(name).or_default();
        *kept = kept.max(load);
    }
    let mut programs: Vec<_> = programs
        .into_iter()
        .filter(|(_, load)| *load >= LEAST)
        .collect();
    programs.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    programs.truncate(most);
    programs
}

/// `GeForce RTX 3070` for `NVIDIA GeForce RTX 3070 Laptop GPU`.
fn short_name(full: &str) -> String {
    let plain = full.replace("(R)", "").replace("(TM)", "");
    let words: Vec<&str> = plain.split_whitespace().collect();
    let short = words.join(" ");
    let short = short
        .strip_prefix("NVIDIA ")
        .or_else(|| short.strip_prefix("AMD "))
        .unwrap_or(&short);
    let short = short.strip_suffix(" Laptop GPU").unwrap_or(short);
    short.to_owned()
}

/// A share of 0 to 100, rounded.
fn percent(share: f64) -> u8 {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between 0 and 100"
    )]
    let whole = share.clamp(0.0, 100.0).round() as u8;
    whole
}

/// The driver's tenths of a degree, or none for the zero that stands for
/// "not known".
fn degrees(tenths: u32) -> Option<u8> {
    let whole = tenths.saturating_add(5) / 10;
    // A sensor that says more than this is not telling the truth.
    (1..=150)
        .contains(&whole)
        .then(|| u8::try_from(whole).ok())
        .flatten()
}

/// The readings of the last ten minutes.
#[derive(Debug, Default)]
struct Past {
    readings: VecDeque<(i64, u8, Option<u8>)>,
}

impl Past {
    fn add(&mut self, at: i64, load: u8, heat: Option<u8>) {
        // The clock went back: what came before has no place on the chart.
        if self.readings.back().is_some_and(|(last, ..)| *last >= at) {
            self.readings.clear();
        }
        self.readings.push_back((at, load, heat));
        while self
            .readings
            .front()
            .is_some_and(|(first, ..)| at - first > TEN_MINUTES)
        {
            self.readings.pop_front();
        }
    }

    fn loads(&self) -> Vec<(i64, u8)> {
        let now = self.readings.back().map_or(0, |(at, ..)| *at);
        self.readings
            .iter()
            .filter(|(at, ..)| now - at <= MINUTE)
            .map(|(at, load, _)| (*at, *load))
            .collect()
    }

    /// The highest of every ten seconds, and the last reading as it is.
    fn heats(&self) -> Vec<(i64, u8)> {
        let mut points: Vec<(i64, u8)> = Vec::new();
        let mut step = None;
        for (at, _, heat) in &self.readings {
            let Some(heat) = *heat else { continue };
            match points.last_mut() {
                Some(point) if step == Some(at / STEP) => *point = (*at, heat.max(point.1)),
                _ => points.push((*at, heat)),
            }
            step = Some(at / STEP);
        }
        if let (Some(point), Some((_, _, Some(heat)))) = (points.last_mut(), self.readings.back()) {
            point.1 = *heat;
        }
        points
    }
}

#[cfg(windows)]
pub use system::read;

#[cfg(windows)]
mod system {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::path::Path;
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use kaleo_core::win::apps::{program_description, shell};
    use tracing::{debug, warn};
    use windows::Win32::Foundation::{CloseHandle, LUID};
    use windows::Win32::System::Performance::{
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
        PdhOpenQueryW,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::{PCWSTR, PWSTR, w};

    use super::{App, Gpu, Heat, Past, busiest, card, degrees, engine, load, percent, short_name};
    use crate::local::com::Com;
    use crate::local::ring::now;

    /// Two widgets asking at once count as one reading.
    const TOGETHER: i64 = 1_500;
    /// The cards are listed again this often: one may be plugged in, or
    /// its driver updated.
    const LIST_EVERY: i64 = 60_000;
    /// With no widget asking for this long, the counters are opened anew.
    const APART: i64 = 10_000;
    const APPS: usize = 2;
    /// An 18 px icon on a 200% screen.
    const ICON_PX: u32 = 36;
    const REMEMBER: usize = 32;
    /// A card with less memory of its own than this uses the PC's.
    const OWN: u64 = 1 << 30;

    // The kernel's own questions about a graphics card, as Task Manager
    // asks them. Declared here because the app has no other use for the
    // driver kit's part of `windows`.
    windows::core::link!("gdi32.dll" "system" fn D3DKMTEnumAdapters2(cards: *mut Cards) -> i32);
    windows::core::link!("gdi32.dll" "system" fn D3DKMTOpenAdapterFromLuid(open: *mut Open) -> i32);
    windows::core::link!("gdi32.dll" "system" fn D3DKMTQueryAdapterInfo(question: *mut Question) -> i32);
    windows::core::link!("gdi32.dll" "system" fn D3DKMTCloseAdapter(handle: *const u32) -> i32);

    /// `D3DKMT_ENUMADAPTERS2`
    #[repr(C)]
    struct Cards {
        count: u32,
        cards: *mut Listed,
    }

    /// `D3DKMT_ADAPTERINFO`
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Listed {
        handle: u32,
        luid: LUID,
        sources: u32,
        precise: i32,
    }

    /// `D3DKMT_OPENADAPTERFROMLUID`
    #[repr(C)]
    struct Open {
        luid: LUID,
        handle: u32,
    }

    /// `D3DKMT_QUERYADAPTERINFO`
    #[repr(C)]
    struct Question {
        handle: u32,
        kind: i32,
        answer: *mut c_void,
        size: u32,
    }

    /// What is asked: the structure of the answer and its number.
    trait Answer: Copy {
        const KIND: i32;
        const EMPTY: Self;
    }

    /// `D3DKMT_SEGMENTSIZEINFO`: memory of its own, and shared with the PC.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Memory {
        own: u64,
        own_of_pc: u64,
        shared: u64,
    }

    impl Answer for Memory {
        const KIND: i32 = 3;
        const EMPTY: Self = Self {
            own: 0,
            own_of_pc: 0,
            shared: 0,
        };
    }

    /// `D3DKMT_ADAPTERREGISTRYINFO`: four names, the card's first.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Names([[u16; 260]; 4]);

    impl Answer for Names {
        const KIND: i32 = 8;
        const EMPTY: Self = Self([[0; 260]; 4]);
    }

    /// `D3DKMT_ADAPTERTYPE`, a set of flags.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Kind(u32);

    impl Answer for Kind {
        const KIND: i32 = 15;
        const EMPTY: Self = Self(0);
    }

    impl Kind {
        /// It draws (bit 0) and is no program pretending to be a card (2).
        const fn real(self) -> bool {
            self.0 & 1 != 0 && self.0 & 4 == 0
        }
    }

    /// `D3DKMT_NODE_PERFDATA`: engine 0, which is the 3D one. Hertz.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Engine {
        place: u32,
        part: u32,
        speed: u64,
        most: u64,
        most_overclocked: u64,
        volts: [u32; 3],
        wait: u64,
    }

    impl Answer for Engine {
        const KIND: i32 = 61;
        const EMPTY: Self = Self {
            place: 0,
            part: 0,
            speed: 0,
            most: 0,
            most_overclocked: 0,
            volts: [0; 3],
            wait: 0,
        };
    }

    /// `D3DKMT_ADAPTER_PERFDATA`
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct State {
        part: u32,
        memory_speeds: [u64; 3],
        memory_traffic: u64,
        bus_traffic: u64,
        /// Turns a minute.
        fan: u32,
        /// Tenths of a percent of the most it may draw.
        power: u32,
        /// Tenths of a degree.
        heat: u32,
        power_override: u8,
    }

    impl Answer for State {
        const KIND: i32 = 62;
        const EMPTY: Self = Self {
            part: 0,
            memory_speeds: [0; 3],
            memory_traffic: 0,
            bus_traffic: 0,
            fan: 0,
            power: 0,
            heat: 0,
            power_override: 0,
        };
    }

    /// `D3DKMT_ADAPTER_PERFDATACAPS`
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Limits {
        part: u32,
        memory_traffic: u64,
        bus_traffic: u64,
        fan: u32,
        /// Tenths of a degree: where damage begins, and where it slows down.
        heat_most: u32,
        heat_slows: u32,
    }

    impl Answer for Limits {
        const KIND: i32 = 63;
        const EMPTY: Self = Self {
            part: 0,
            memory_traffic: 0,
            bus_traffic: 0,
            fan: 0,
            heat_most: 0,
            heat_slows: 0,
        };
    }

    // As d3dkmthk.h has them: a wrong size would have Windows write past
    // the end, or turn the question down.
    const _: () = assert!(
        size_of::<Listed>() == 20
            && size_of::<Cards>() == 16
            && size_of::<Open>() == 12
            && size_of::<Question>() == 24
            && size_of::<Memory>() == 24
            && size_of::<Names>() == 2080
            && size_of::<Engine>() == 56
            && size_of::<State>() == 64
            && size_of::<Limits>() == 40
    );

    const fn number(luid: LUID) -> u64 {
        ((luid.HighPart.cast_unsigned() as u64) << 32) | luid.LowPart as u64
    }

    /// A card, open. Dropped: closed.
    struct Handle(u32);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: opened by Windows for this app, closed once.
            let _ = unsafe { D3DKMTCloseAdapter(&raw const self.0) };
        }
    }

    impl Handle {
        fn open(luid: LUID) -> Option<Self> {
            let mut open = Open { luid, handle: 0 };
            // SAFETY: a local to read and fill.
            let status = unsafe { D3DKMTOpenAdapterFromLuid(&raw mut open) };
            (status >= 0).then_some(Self(open.handle))
        }

        fn ask<T: Answer>(&self) -> Option<T> {
            let mut answer = T::EMPTY;
            let mut question = Question {
                handle: self.0,
                kind: T::KIND,
                answer: (&raw mut answer).cast(),
                size: u32::try_from(size_of::<T>()).ok()?,
            };
            // SAFETY: an open card, and room for the answer with its size,
            // both outliving the call.
            let status = unsafe { D3DKMTQueryAdapterInfo(&raw mut question) };
            (status >= 0).then_some(answer)
        }
    }

    /// What doesn't change about the card that is shown.
    #[derive(Clone)]
    struct Card {
        luid: LUID,
        name: String,
        memory: Memory,
        limit: Option<u8>,
        /// The PC has another, and this one may be switched off meanwhile.
        one_of_more: bool,
    }

    /// The card with the most memory of its own: the one games use.
    fn find() -> Option<Card> {
        let mut cards = Cards {
            count: 0,
            cards: std::ptr::null_mut(),
        };
        // SAFETY: without a list, this only counts.
        let counted = unsafe { D3DKMTEnumAdapters2(&raw mut cards) };
        if counted < 0 || cards.count == 0 {
            return None;
        }
        let mut list = vec![Listed::default(); usize::try_from(cards.count).ok()?];
        cards.cards = list.as_mut_ptr();
        // SAFETY: a list with room for the number of cards it is given.
        let listed = unsafe { D3DKMTEnumAdapters2(&raw mut cards) };
        if listed < 0 {
            return None;
        }
        list.truncate(usize::try_from(cards.count).unwrap_or(0));
        // Every one of them came open, and is closed at the end of this.
        let cards: Vec<(LUID, Handle)> = list
            .iter()
            .map(|one| (one.luid, Handle(one.handle)))
            .collect();
        let real: Vec<(LUID, &Handle, Memory)> = cards
            .iter()
            .filter(|(_, handle)| handle.ask::<Kind>().is_some_and(Kind::real))
            .filter_map(|(luid, handle)| Some((*luid, handle, handle.ask::<Memory>()?)))
            .collect();
        let (luid, handle, memory) = real.iter().max_by_key(|(_, _, memory)| memory.own)?;
        let name = handle.ask::<Names>().map_or_else(String::new, |names| {
            let [first, ..] = names.0;
            let end = first
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(first.len());
            short_name(&String::from_utf16_lossy(&first[..end]))
        });
        Some(Card {
            luid: *luid,
            name,
            memory: *memory,
            limit: handle.ask::<Limits>().and_then(|limits| {
                degrees(limits.heat_slows).or_else(|| degrees(limits.heat_most))
            }),
            one_of_more: real.len() > 1,
        })
    }

    /// Windows' counters, open. Dropped: closed.
    struct Counters {
        query: PDH_HQUERY,
        engines: PDH_HCOUNTER,
        own: PDH_HCOUNTER,
        shared: PDH_HCOUNTER,
    }

    // SAFETY: only used under READER's lock, and these handles belong to
    // the process, not to a thread.
    unsafe impl Send for Counters {}

    impl Drop for Counters {
        fn drop(&mut self) {
            // SAFETY: opened by PdhOpenQueryW, closed once.
            let _ = unsafe { PdhCloseQuery(self.query) };
        }
    }

    impl Counters {
        /// Opens them and takes the reading that the first load is measured
        /// from.
        fn open() -> Option<Self> {
            let mut query = PDH_HQUERY::default();
            // SAFETY: the live counters, and a local to fill.
            if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &raw mut query) } != 0 {
                return None;
            }
            let mut counters = Self {
                query,
                engines: PDH_HCOUNTER::default(),
                own: PDH_HCOUNTER::default(),
                shared: PDH_HCOUNTER::default(),
            };
            counters.engines = counters.add(w!(r"\GPU Engine(*)\Utilization Percentage"))?;
            counters.own = counters.add(w!(r"\GPU Adapter Memory(*)\Dedicated Usage"))?;
            counters.shared = counters.add(w!(r"\GPU Adapter Memory(*)\Shared Usage"))?;
            counters.collect().then_some(counters)
        }

        fn add(&self, path: PCWSTR) -> Option<PDH_HCOUNTER> {
            let mut counter = PDH_HCOUNTER::default();
            // SAFETY: an open query, a constant path and a local to fill.
            let status = unsafe { PdhAddEnglishCounterW(self.query, path, 0, &raw mut counter) };
            (status == 0).then_some(counter)
        }

        fn collect(&self) -> bool {
            // SAFETY: an open query.
            unsafe { PdhCollectQueryData(self.query) == 0 }
        }

        /// Every counter behind a `*`, by name.
        fn values(counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
            let (mut bytes, mut count) = (0, 0);
            // SAFETY: without a list, this only says how much room it needs.
            let status = unsafe {
                PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &raw mut bytes,
                    &raw mut count,
                    None,
                )
            };
            if status != PDH_MORE_DATA || bytes == 0 {
                return Vec::new();
            }
            // The names follow the values in the same room.
            let room = usize::try_from(bytes).unwrap_or(0);
            let mut items = vec![
                PDH_FMT_COUNTERVALUE_ITEM_W::default();
                room.div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())
            ];
            // SAFETY: at least as many bytes as it asked for, aligned.
            let status = unsafe {
                PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &raw mut bytes,
                    &raw mut count,
                    Some(items.as_mut_ptr()),
                )
            };
            if status != 0 {
                return Vec::new();
            }
            items
                .iter()
                .take(usize::try_from(count).unwrap_or(0))
                .filter(|item| item.FmtValue.CStatus == 0 && !item.szName.is_null())
                .filter_map(|item| {
                    // SAFETY: a name inside `items`, ended with a zero.
                    let name = unsafe { item.szName.to_string() }.ok()?;
                    // SAFETY: PDH_FMT_DOUBLE fills this one.
                    let value = unsafe { item.FmtValue.Anonymous.doubleValue };
                    Some((name, value))
                })
                .collect()
        }

        /// Bytes the card uses, by one of the memory counters.
        fn bytes(counter: PDH_HCOUNTER, luid: u64) -> u64 {
            let sum: f64 = Self::values(counter)
                .iter()
                .filter(|(name, _)| {
                    name.strip_prefix("luid_")
                        .and_then(card)
                        .is_some_and(|(one, _)| one == luid)
                })
                .map(|(_, bytes)| bytes)
                .sum();
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a number of bytes"
            )]
            let whole = sum.max(0.0) as u64;
            whole
        }
    }

    #[derive(Default)]
    struct Reader {
        counters: Option<Counters>,
        /// When the cards were listed, and the one that is shown.
        card: Option<(i64, Option<Card>)>,
        past: Past,
        last: Option<(i64, Gpu)>,
        /// When a widget that lists the programs last asked.
        apps_wanted: i64,
        /// Each program's name and icon, read once.
        programs: HashMap<String, (String, Option<String>)>,
    }

    static READER: Mutex<Option<Reader>> = Mutex::new(None);

    /// The graphics card now, or none in a PC (or a virtual one) without.
    /// Can take half a second the first time: not for the main thread.
    pub fn read(apps: bool) -> Option<Gpu> {
        // Held while it reads, so that two widgets read once.
        let mut reader = READER.lock().unwrap_or_else(PoisonError::into_inner);
        reader.get_or_insert_default().read(apps)
    }

    impl Reader {
        fn read(&mut self, apps: bool) -> Option<Gpu> {
            let at = now();
            if apps {
                self.apps_wanted = at;
            }
            if let Some((last, gpu)) = &self.last
                && (0..TOGETHER).contains(&(at - last))
            {
                return Some(gpu.clone());
            }
            let card = self.card(at)?;
            let gpu = self.measure(&card, at)?;
            self.last = Some((at, gpu.clone()));
            Some(gpu)
        }

        fn card(&mut self, at: i64) -> Option<Card> {
            if let Some((listed, card)) = &self.card
                && (0..LIST_EVERY).contains(&(at - listed))
            {
                return card.clone();
            }
            let card = find();
            if self.card.is_none() {
                debug!(found = card.is_some(), "gpu: the cards are listed");
            }
            self.card = Some((at, card.clone()));
            card
        }

        fn measure(&mut self, card: &Card, at: i64) -> Option<Gpu> {
            // A load is measured since the last reading: after a pause, that
            // would be the pause's.
            let paused = self
                .last
                .as_ref()
                .is_none_or(|(last, _)| !(0..APART).contains(&(at - last)));
            if paused || self.counters.is_none() {
                self.counters = Counters::open();
                std::thread::sleep(Duration::from_millis(500));
            }
            let Some(counters) = self.counters.as_ref().filter(|open| open.collect()) else {
                warn!("gpu: Windows has no counters for it");
                self.counters = None;
                return None;
            };
            let luid = number(card.luid);
            let values = Counters::values(counters.engines);
            let engines: Vec<(u32, &str, f64)> = values
                .iter()
                .filter_map(|(name, load)| {
                    let (pid, card, engine) = engine(name)?;
                    (card == luid).then_some((pid, engine, *load))
                })
                .collect();
            let shared = card.memory.own < OWN;
            let used = Counters::bytes(
                if shared {
                    counters.shared
                } else {
                    counters.own
                },
                luid,
            );
            let busy = load(&engines);
            let resting = card.one_of_more && busy <= 0.0;
            let handle = (!resting).then(|| Handle::open(card.luid)).flatten();
            let state = handle.as_ref().and_then(Handle::ask::<State>);
            let speed = handle.as_ref().and_then(Handle::ask::<Engine>);
            let heat = state.and_then(|state| degrees(state.heat));
            let load = percent(busy);
            self.past.add(at, load, heat);
            let apps = if (0..APART).contains(&(at - self.apps_wanted)) {
                self.apps(&engines)
            } else {
                Vec::new()
            };
            Some(Gpu {
                name: card.name.clone(),
                load,
                mhz: speed
                    .and_then(|engine| u32::try_from(engine.speed / 1_000_000).ok())
                    .filter(|mhz| *mhz > 0),
                used,
                memory: if shared {
                    card.memory.shared
                } else {
                    card.memory.own
                },
                shared,
                heat: Heat {
                    now: heat,
                    limit: card.limit,
                    resting,
                },
                power: state
                    .filter(|state| state.power > 0)
                    .map(|state| percent(f64::from(state.power) / 10.0)),
                fan: state.map(|state| state.fan).filter(|turns| *turns > 0),
                loads: self.past.loads(),
                heats: self.past.heats(),
                apps,
            })
        }

        fn apps(&mut self, engines: &[(u32, &str, f64)]) -> Vec<App> {
            let top = busiest(engines, APPS, program);
            if self.programs.len() > REMEMBER {
                self.programs.clear();
            }
            let new = top
                .iter()
                .any(|(path, _)| !self.programs.contains_key(path));
            // Icons come from the shell, which wants COM on its thread.
            let _com = new.then(Com::enter);
            top.into_iter()
                .map(|(path, load)| {
                    let (name, icon) = self
                        .programs
                        .entry(path)
                        .or_insert_with_key(|path| describe(path))
                        .clone();
                    App {
                        name,
                        icon,
                        load: percent(load),
                    }
                })
                .collect()
        }
    }

    /// The program a process runs. Windows' own services stay out: it
    /// doesn't let a plain app look at them.
    fn program(pid: u32) -> Option<String> {
        // SAFETY: a plain call; closed below.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut path = [0_u16; 1024];
        let mut length = 1024;
        // SAFETY: an open process, and room of the length it is given.
        let named = unsafe {
            QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &raw mut length,
            )
        };
        // SAFETY: opened above, closed once.
        let _ = unsafe { CloseHandle(process) };
        named.ok()?;
        Some(String::from_utf16_lossy(
            path.get(..usize::try_from(length).ok()?)?,
        ))
    }

    /// A program's own name, and its icon.
    fn describe(path: &str) -> (String, Option<String>) {
        let file = Path::new(path);
        let name = program_description(file).unwrap_or_else(|| {
            file.file_stem()
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
        });
        let icon = shell::icon_png(&[path.to_owned()], ICON_PX)
            .map(|png| format!("data:image/png;base64,{}", crate::apps::base64(&png)));
        (name, icon)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_counters_name_says_program_card_and_engine() {
        assert_eq!(
            engine("pid_1234_luid_0x00000000_0x0000D1B5_phys_0_eng_3_engtype_3D"),
            Some((1234, 0xD1B5, "phys_0_eng_3_engtype_3D"))
        );
        assert_eq!(
            engine("pid_8_luid_0x00000001_0x0000000A_phys_0_eng_0_engtype_Copy"),
            Some((8, 0x1_0000_000A, "phys_0_eng_0_engtype_Copy"))
        );
        assert_eq!(engine("_Total"), None);
        assert_eq!(card("0x0_0x1F_phys_0"), Some((0x1F, "phys_0")));
    }

    #[test]
    fn the_load_is_the_busiest_engines() {
        let engines = [(1, "3d", 20.0), (2, "3d", 13.0), (1, "copy", 30.0)];
        assert!((load(&engines) - 33.0).abs() < 0.001);
        assert!((load(&[(1, "3d", 80.0), (2, "3d", 30.0)]) - 100.0).abs() < 0.001);
        assert!(load(&[]).abs() < 0.001);
    }

    #[test]
    fn programs_are_added_up_over_their_processes() {
        let engines = [
            (1, "3d", 7.0),
            (2, "3d", 5.0),
            (2, "video", 9.0),
            (3, "3d", 9.0),
            (4, "3d", 50.0),
            (5, "3d", 0.2),
        ];
        let program = |pid| match pid {
            1 | 2 => Some("browser".to_owned()),
            3 => Some("figma".to_owned()),
            5 => Some("clock".to_owned()),
            // Not this app's to look at.
            _ => None,
        };
        let top = busiest(&engines, 2, program);
        assert_eq!(
            top.iter()
                .map(|(name, load)| (name.as_str(), percent(*load)))
                .collect::<Vec<_>>(),
            [("browser", 12), ("figma", 9)]
        );
        assert_eq!(busiest(&engines, 5, program).len(), 2);
    }

    #[test]
    fn names_go_without_the_maker() {
        assert_eq!(short_name("NVIDIA GeForce RTX 3070"), "GeForce RTX 3070");
        assert_eq!(
            short_name("NVIDIA GeForce RTX 4060 Laptop GPU"),
            "GeForce RTX 4060"
        );
        assert_eq!(short_name("AMD Radeon(TM) Graphics"), "Radeon Graphics");
        assert_eq!(
            short_name("Intel(R) Iris(R) Xe Graphics"),
            "Intel Iris Xe Graphics"
        );
    }

    #[test]
    fn a_zero_is_not_a_temperature() {
        assert_eq!(degrees(0), None);
        assert_eq!(degrees(614), Some(61));
        assert_eq!(degrees(616), Some(62));
        assert_eq!(degrees(u32::MAX), None);
    }

    #[test]
    fn the_charts_keep_a_minute_and_ten() {
        let mut past = Past::default();
        for second in (0..=900).step_by(2) {
            past.add(second * 1000, 50, Some(60));
        }
        assert_eq!(past.loads().first(), Some(&(840_000, 50)));
        assert_eq!(past.loads().len(), 31);
        let heats = past.heats();
        assert_eq!(heats.len(), 61);
        assert_eq!(heats.last(), Some(&(900_000, 60)));
    }

    #[test]
    fn a_short_peak_stays_on_the_chart_and_the_end_is_now() {
        let mut past = Past::default();
        for (at, heat) in [
            (1000, 60),
            (3000, 75),
            (5000, 61),
            (11_000, 80),
            (13_000, 62),
        ] {
            past.add(at, 0, Some(heat));
        }
        assert_eq!(past.heats(), [(5000, 75), (13_000, 62)]);
        past.add(15_000, 0, None);
        assert_eq!(past.heats().len(), 2);
    }

    #[test]
    fn a_clock_that_goes_back_starts_over() {
        let mut past = Past::default();
        past.add(50_000, 10, None);
        past.add(20_000, 20, None);
        assert_eq!(past.loads(), [(20_000, 20)]);
    }
}
