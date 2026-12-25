//! Menu bar widgets. Each status item is ONE template image (black + alpha, so macOS tints it
//! for light and dark menu bars) drawn with AppKit: the text is the system font, the shapes are
//! anti-aliased, and every widget has a fixed width so the bar never jitters.
//!
//! A widget is a row of `Part`s: a two-line label/value block, a mini chart, a ring, a battery...
//! Everything is laid out in points and drawn at 2x into an 18 pt high bitmap.

pub struct Img {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    /// Black ink macOS tints for the menu bar. False for the coloured PingBar status dot.
    pub template: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// Small caps label above a value. `reserve` is the widest value expected: the widget
    /// never gets narrower than it, so the menu bar does not jump around.
    Mini {
        label: String,
        value: String,
        reserve: std::borrow::Cow<'static, str>,
    },
    /// One line value, vertically centred.
    Value {
        text: String,
        reserve: std::borrow::Cow<'static, str>,
    },
    /// Two rows with an arrow and a rate each (network).
    Rows {
        up: String,
        down: String,
    },
    /// `cols` is the number of columns (a line uses twice as many points).
    Bars {
        vals: std::sync::Arc<[f32]>,
        max: f32,
        cols: usize,
    },
    Line {
        vals: std::sync::Arc<[f32]>,
        max: f32,
        cols: usize,
    },
    /// Filled clockwise from 12 o'clock.
    Ring(f32),
    /// A filled wedge, clockwise from 12 o'clock (Stats' pie chart).
    Pie(f32),
    /// PingBar's status icon, in colour: the centre is the latency (0 good, 1 fair, 2 slow, 3 bad,
    /// 4 captive portal, 5 offline), the ring the packet loss (0 good, 1 warning, 2 bad, 3 still
    /// collecting samples).
    Status {
        lat: u8,
        loss: u8,
    },
    /// A separator at an opacity (percent) of its own.
    Rule(u8),
    /// Slim progress capsule.
    Capsule(f32),
    Battery {
        frac: f32,
        charging: bool,
    },
    /// 0..=4 bars.
    Signal(u8),
    /// Icon of the hide chevron: `chevron`, `arrow`, `dots` or `eye`.
    Glyph {
        style: String,
        open: bool,
    },
    /// F13: a custom module icon — an SF Symbol (`symbol`, drawn as a black template macOS tints)
    /// or an emoji/glyph drawn as coloured text.
    Icon {
        text: String,
        symbol: bool,
    },
    Separator,
}

#[cfg(target_os = "macos")]
mod draw;
#[cfg(target_os = "macos")]
pub use draw::{compose, compose_on, icon_png, mixed, to_nsimage};

/// Windows and Linux have no AppKit drawing yet: the tray gets no picture, only its text, so an
/// empty image stands in for the rendered widget.
#[cfg(not(target_os = "macos"))]
pub fn compose(_parts: &[Part]) -> Img {
    Img { w: 0, h: 0, rgba: Vec::new(), template: true }
}
