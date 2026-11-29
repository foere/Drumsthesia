use iced_wgpu::core::{Font, Pixels, Size};
use iced_wgpu::graphics::Viewport;

/// Font used by the menus (bundled, so text looks the same everywhere).
pub const UI_FONT: Font = Font::with_name("Roboto");

pub struct IcedManager {
    pub renderer: iced_wgpu::Renderer,
    pub viewport: Viewport,
}

impl IcedManager {
    pub fn new(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        physical_size: (u32, u32),
        scale_factor: f64,
    ) -> Self {
        iced_wgpu::graphics::text::font_system()
            .write()
            .expect("font system")
            .load_font(std::borrow::Cow::Borrowed(include_bytes!(
                "./Roboto-Regular.ttf"
            )));

        let engine = iced_wgpu::Engine::new(
            adapter,
            device.clone(),
            queue.clone(),
            format,
            None,
            iced_wgpu::graphics::Shell::headless(),
        );
        let renderer = iced_wgpu::Renderer::new(engine, UI_FONT, Pixels(16.0));

        Self {
            renderer,
            viewport: Self::make_viewport(physical_size, scale_factor),
        }
    }

    fn make_viewport(physical_size: (u32, u32), scale_factor: f64) -> Viewport {
        Viewport::with_physical_size(
            Size::new(physical_size.0.max(1), physical_size.1.max(1)),
            scale_factor as f32,
        )
    }

    pub fn resize(&mut self, physical_size: (u32, u32), scale_factor: f64) {
        self.viewport = Self::make_viewport(physical_size, scale_factor);
    }

    /// Draw the UI that was last laid out on top of `view`.
    pub fn present(&mut self, format: wgpu::TextureFormat, view: &wgpu::TextureView) {
        self.renderer.present(None, format, view, &self.viewport);
    }
}
