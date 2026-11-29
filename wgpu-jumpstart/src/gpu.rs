use std::sync::Arc;

use super::color::Color;
use super::GpuInitError;

pub struct Gpu {
    pub device: wgpu::Device,
    pub adapter: wgpu::Adapter,
    pub queue: wgpu::Queue,
    pub encoder: wgpu::CommandEncoder,
}

impl Gpu {
    /// Create a GPU device and a surface for `window`.
    pub async fn for_window(
        instance: &wgpu::Instance,
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<(Self, Surface), GpuInitError> {
        let surface = instance
            .create_surface(window)
            .map_err(|e| GpuInitError::Surface(e.to_string()))?;
        let gpu = Self::new(instance, Some(&surface)).await?;
        let surface = Surface::new(&gpu, surface, width, height);

        Ok((gpu, surface))
    }

    pub async fn new(
        instance: &wgpu::Instance,
        compatible_surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, GpuInitError> {
        let power_preference =
            wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference,
                compatible_surface,
                force_fallback_adapter: false,
            })
            .await
            .map_err(|_| GpuInitError::AdapterRequest)?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(GpuInitError::DeviceRequest)?;

        let encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        let adapter_info = adapter.get_info();
        log::info!("Using {} ({:?})", adapter_info.name, adapter_info.backend);

        Ok(Self {
            device,
            adapter,
            queue,
            encoder,
        })
    }

    pub fn clear(&mut self, view: &wgpu::TextureView, color: Color) {
        let rgb = color.into_linear_rgb();
        self.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: rgb[0] as f64,
                        g: rgb[1] as f64,
                        b: rgb[2] as f64,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
    }

    /// Begin a render pass that draws on top of what's already in `view`.
    pub fn load_pass<'a>(&'a mut self, view: &'a wgpu::TextureView) -> wgpu::RenderPass<'a> {
        self.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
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
        })
    }

    pub fn submit(&mut self) {
        let new_encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        // Swap in a fresh encoder so the current frame can be finished.
        let encoder = std::mem::replace(&mut self.encoder, new_encoder);
        self.queue.submit(Some(encoder.finish()));
    }
}

pub struct Surface {
    surface: wgpu::Surface<'static>,
    surface_configuration: wgpu::SurfaceConfiguration,
}

impl Surface {
    pub fn new(gpu: &Gpu, surface: wgpu::Surface<'static>, width: u32, height: u32) -> Self {
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = if caps.formats.contains(&super::TEXTURE_FORMAT) {
            super::TEXTURE_FORMAT
        } else {
            log::warn!(
                "{:?} not supported by the surface, using {:?}",
                super::TEXTURE_FORMAT,
                caps.formats.first()
            );
            caps.formats.first().copied().unwrap_or(super::TEXTURE_FORMAT)
        };
        let surface_configuration = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        };

        surface.configure(&gpu.device, &surface_configuration);

        Self {
            surface,
            surface_configuration,
        }
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.surface_configuration.format
    }

    #[inline]
    pub fn get_current_texture(&mut self) -> Result<wgpu::SurfaceTexture, wgpu::SurfaceError> {
        self.surface.get_current_texture()
    }

    pub fn resize_swap_chain(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        self.surface_configuration.width = width.max(1);
        self.surface_configuration.height = height.max(1);

        self.surface.configure(device, &self.surface_configuration);
    }
}

/// Convenience for windowing code: a surface target from a shared window.
pub fn surface_target<W>(window: Arc<W>) -> wgpu::SurfaceTarget<'static>
where
    W: wgpu::WindowHandle + 'static,
{
    wgpu::SurfaceTarget::from(window)
}
