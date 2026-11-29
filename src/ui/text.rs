//! Small text API for on-screen overlays, shaped like the subset of the old
//! `wgpu_glyph` API the scenes use, so scene code stays simple. Rendered by
//! [`super::TextRenderer`] with cryoglyph (iced's glyphon fork).

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HorizontalAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VerticalAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Layout {
    pub h_align: HorizontalAlign,
    pub v_align: VerticalAlign,
    /// Wrap lines to the screen width.
    pub wrap: bool,
}

impl Layout {
    pub fn default_single_line() -> Self {
        Self::default()
    }

    pub fn default_wrap() -> Self {
        Self {
            wrap: true,
            ..Self::default()
        }
    }

    pub fn h_align(mut self, h_align: HorizontalAlign) -> Self {
        self.h_align = h_align;
        self
    }

    pub fn v_align(mut self, v_align: VerticalAlign) -> Self {
        self.v_align = v_align;
        self
    }
}

/// A run of text with one colour and size.
#[derive(Debug, Clone)]
pub struct Text {
    pub text: String,
    pub color: [f32; 4],
    /// Text height in logical pixels.
    pub scale: f32,
}

impl Text {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            color: [1.0, 1.0, 1.0, 1.0],
            scale: 16.0,
        }
    }

    pub fn with_color(mut self, color: [f32; 4]) -> Self {
        self.color = color;
        self
    }

    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }
}

/// A block of text anchored at `screen_position` (logical pixels).
#[derive(Debug, Clone, Default)]
pub struct Section {
    pub text: Vec<Text>,
    pub screen_position: (f32, f32),
    pub layout: Layout,
}
