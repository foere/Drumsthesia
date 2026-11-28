use cryoglyph::{
    cosmic_text::Align, fontdb, Attrs, Buffer, Cache, Color, Family, FontSystem, Metrics,
    Resolution, Shaping, SwashCache, TextArea, TextAtlas, TextBounds, Viewport,
};
use wgpu_jumpstart::Gpu;

use super::text::{HorizontalAlign, Section, Text, VerticalAlign};

/// Font size relative to the old glyph-brush "scale" (which measured the
/// full ascent-to-descent height), so text keeps its previous size.
const SIZE_FROM_SCALE: f32 = 0.85;

pub struct TextRenderer {
    font_system: FontSystem,
    swash_cache: SwashCache,
    atlas: TextAtlas,
    viewport: Viewport,
    renderer: cryoglyph::TextRenderer,
    queue: Vec<Section>,
}

impl TextRenderer {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        // Only the bundled font: no system font scan, same look everywhere.
        let mut db = fontdb::Database::new();
        db.load_font_data(include_bytes!("./Roboto-Regular.ttf").to_vec());
        let font_system = FontSystem::new_with_locale_and_db("en-US".into(), db);

        let cache = Cache::new(&gpu.device);
        let mut atlas = TextAtlas::new(&gpu.device, &gpu.queue, &cache, format);
        let viewport = Viewport::new(&gpu.device, &cache);
        let renderer = cryoglyph::TextRenderer::new(
            &mut atlas,
            &gpu.device,
            wgpu::MultisampleState::default(),
            None,
        );

        Self {
            font_system,
            swash_cache: SwashCache::new(),
            atlas,
            viewport,
            renderer,
            queue: Vec::new(),
        }
    }

    pub fn queue_text(&mut self, section: Section) {
        self.queue.push(section);
    }

    pub fn queue_fps(&mut self, fps: f64) {
        self.queue_text(Section {
            text: vec![Text::new(&format!("FPS: {}", fps.round() as u32)).with_scale(20.0)],
            screen_position: (0.0, 5.0),
            ..Default::default()
        });
    }

    /// Lay out a section; returns the buffer and its top-left in logical px.
    fn layout(&mut self, section: &Section, screen_w: f32) -> (Buffer, f32, f32) {
        let scale = section.text.first().map_or(16.0, |t| t.scale);
        let size = scale * SIZE_FROM_SCALE;
        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(size, size * 1.2));
        let attrs = Attrs::new().family(Family::Name("Roboto"));
        let align = match section.layout.h_align {
            HorizontalAlign::Left => None,
            HorizontalAlign::Center => Some(Align::Center),
            HorizontalAlign::Right => Some(Align::Right),
        };
        let spans = section.text.iter().map(|t| {
            let [r, g, b, a] = t.color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
            (t.text.as_str(), attrs.clone().color(Color::rgba(r, g, b, a)))
        });

        let wrap_width = section.layout.wrap.then_some(screen_w);
        buffer.set_size(&mut self.font_system, wrap_width, None);
        buffer.set_rich_text(&mut self.font_system, spans.clone(), &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.font_system, false);

        let width = buffer.layout_runs().map(|r| r.line_w).fold(0.0, f32::max);
        let height = buffer.layout_runs().count() as f32 * size * 1.2;

        // Re-lay out at the measured width so multi-line text aligns per line.
        if align.is_some() {
            buffer.set_size(&mut self.font_system, Some(width.ceil() + 1.0), None);
            buffer.set_rich_text(&mut self.font_system, spans, &attrs, Shaping::Advanced, align);
            buffer.shape_until_scroll(&mut self.font_system, false);
        }

        let (x, y) = section.screen_position;
        let left = match section.layout.h_align {
            HorizontalAlign::Left => x,
            HorizontalAlign::Center => x - width / 2.0,
            HorizontalAlign::Right => x - width,
        };
        let top = match section.layout.v_align {
            VerticalAlign::Top => y,
            VerticalAlign::Center => y - height / 2.0,
            VerticalAlign::Bottom => y - height,
        };
        (buffer, left, top)
    }

    /// Draw everything queued this frame on top of `view`.
    pub fn render(
        &mut self,
        logical_size: (f32, f32),
        scale_factor: f32,
        gpu: &mut Gpu,
        view: &wgpu::TextureView,
    ) {
        let sections = std::mem::take(&mut self.queue);
        let laid_out: Vec<(Buffer, f32, f32)> = sections
            .iter()
            .map(|s| self.layout(s, logical_size.0))
            .collect();

        let width = (logical_size.0 * scale_factor).round() as u32;
        let height = (logical_size.1 * scale_factor).round() as u32;
        self.viewport
            .update(&gpu.queue, Resolution { width, height });

        let areas = laid_out.iter().map(|(buffer, left, top)| TextArea {
            buffer,
            left: left * scale_factor,
            top: top * scale_factor,
            scale: scale_factor,
            bounds: TextBounds {
                left: 0,
                top: 0,
                right: width as i32,
                bottom: height as i32,
            },
            default_color: Color::rgb(255, 255, 255),
        });

        if let Err(err) = self.renderer.prepare(
            &gpu.device,
            &gpu.queue,
            &mut gpu.encoder,
            &mut self.font_system,
            &mut self.atlas,
            &self.viewport,
            areas,
            &mut self.swash_cache,
        ) {
            log::warn!("text prepare: {err:?}");
            return;
        }

        {
            let mut pass = gpu.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("text"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if let Err(err) = self.renderer.render(&self.atlas, &self.viewport, &mut pass) {
                log::warn!("text render: {err:?}");
            }
        }
        self.atlas.trim();
    }
}
