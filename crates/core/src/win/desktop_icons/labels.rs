//! How much room the name under an icon takes (KD-576): measured with the
//! font Windows writes it in, in the width its grid gives it. Windows tells
//! where an icon is and not how wide its name is, and the whole of its room
//! reaches over what only stands beside it.
//!
//! A name is read and measured here and then let go: it isn't kept, sent or
//! written to the log.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateFontIndirectW, DRAW_TEXT_FORMAT, DT_CALCRECT, DT_CENTER,
    DT_EDITCONTROL, DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW,
    HDC, HFONT, HGDIOBJ, LOGFONTW, SelectObject,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{SHGetNameFromIDList, SIGDN_NORMALDISPLAY};
use windows::Win32::UI::WindowsAndMessaging::SPI_GETICONTITLELOGFONT;

use crate::appbar::to_px;
use crate::glass::names::{Cells, Label};
use crate::win::monitor;

/// All the names together get this long: the places are waited for.
const LIMIT: Duration = Duration::from_millis(200);
/// What the grid may keep free of a name's width, in DIP.
const MARGIN_DIP: f64 = 8.0;
const DPI: f64 = 96.0;

/// Measures names on this thread. Dropping it gives its font back.
pub struct Labels {
    dc: HDC,
    font: HFONT,
    before: HGDIOBJ,
    /// The width a name is wrapped in: the least and the most it may be.
    room: [i32; 2],
    began: Instant,
}

impl Labels {
    /// For the grid `cells` of the window `list`. `None` where Windows
    /// doesn't say what it writes the names in.
    pub fn new(list: HWND, cells: &Cells) -> Option<Self> {
        let scale = monitor::scale_for(list);
        let mut font = LOGFONTW::default();
        #[expect(clippy::cast_possible_truncation)] // The size of a struct.
        let size = size_of::<LOGFONTW>() as u32;
        // SAFETY: `font` is a valid out-pointer of the size that is given.
        unsafe {
            SystemParametersInfoForDpi(
                SPI_GETICONTITLELOGFONT.0,
                size,
                Some((&raw mut font).cast()),
                0,
                to_px(DPI, scale).cast_unsigned(),
            )
        }
        .ok()?;
        // SAFETY: `font` is as Windows filled it in.
        let font = unsafe { CreateFontIndirectW(&raw const font) };
        if font.is_invalid() {
            return None;
        }
        // SAFETY: a device context of the screen's kind, ours to delete.
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            // SAFETY: made above, and in no device context.
            let _ = unsafe { DeleteObject(font.into()) };
            return None;
        }
        // SAFETY: both are ours and live until `drop`.
        let before = unsafe { SelectObject(dc, font.into()) };
        let across = cells.spacing.0.max(1);
        Some(Self {
            dc,
            font,
            before,
            room: [(across - to_px(MARGIN_DIP, scale)).max(1), across],
            began: Instant::now(),
        })
    }

    /// The room the name of `item`, one of the desktop's, takes. `None` where
    /// it can't be told, or not in time.
    pub fn of(&self, item: *const ITEMIDLIST) -> Option<Label> {
        if self.began.elapsed() > LIMIT {
            return None;
        }
        // SAFETY: `item` is a live item of the desktop's own folder, which is
        // the root such a list starts from.
        let name = unsafe { SHGetNameFromIDList(item, SIGDN_NORMALDISPLAY) }.ok()?;
        // SAFETY: a string Windows ended with a zero.
        let mut words = unsafe { name.as_wide() }.to_vec();
        // SAFETY: ours to free, once.
        unsafe { CoTaskMemFree(Some(name.as_ptr().cast())) };
        if words.is_empty() {
            return None;
        }
        let (width, line) = self.measure(&mut words, 0, DT_SINGLELINE)?;
        let [least, _] = self.room;
        if width <= least {
            return Some(Label {
                width,
                height: line,
            });
        }
        let mut label = Label {
            width: 0,
            height: 0,
        };
        for room in self.room {
            let (wide, high) = self.measure(&mut words, room, DT_WORDBREAK | DT_EDITCONTROL)?;
            // One long word is broken where the room ends.
            let broken = width.div_euclid(room) + 1;
            let rows = if wide > room { broken } else { 1 };
            label.width = label.width.max(wide.min(room));
            label.height = label.height.max(high).max(rows * line);
        }
        Some(label)
    }

    fn measure(&self, words: &mut [u16], room: i32, how: DRAW_TEXT_FORMAT) -> Option<(i32, i32)> {
        let mut at = RECT {
            right: room,
            ..RECT::default()
        };
        let how = how | DT_CALCRECT | DT_CENTER | DT_NOPREFIX;
        // SAFETY: the device context is ours, `words` and `at` outlive the
        // call, and with DT_CALCRECT nothing is drawn or written to `words`.
        let high = unsafe { DrawTextW(self.dc, words, &raw mut at, how) };
        (high > 0).then_some((at.right - at.left, high))
    }
}

impl Drop for Labels {
    fn drop(&mut self) {
        // SAFETY: the device context is ours, `before` what it came with.
        unsafe { SelectObject(self.dc, self.before) };
        // SAFETY: made in `new`, and deleted once.
        let _ = unsafe { DeleteDC(self.dc) };
        // SAFETY: made in `new`, deleted once, and in no device context now.
        let _ = unsafe { DeleteObject(self.font.into()) };
    }
}
