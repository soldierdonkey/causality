//! Draws a `Scene` with wgpu on its WebGL2 backend. Knows nothing about
//! Markdown or history: the app builds the `Scene`. See `docs/features/renderer.md`.

mod camera;
mod nodes;
mod scene;

pub use camera::Camera;
pub use nodes::{NodeInstance, hex};
pub use scene::{Emphasis, NodeKind, Rect, Scene, SceneNode};

use bytemuck::{Pod, Zeroable};

/// A failure while setting up the GPU. Shown to the reader by the app.
#[derive(Debug)]
pub struct RendererError(pub String);

impl std::fmt::Display for RendererError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RendererError {}

fn err(context: &str, e: impl std::fmt::Display) -> RendererError {
    RendererError(format!("{context}: {e}"))
}

/// Must match `Globals` in `shaders/nodes.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    viewport: [f32; 2],
    center: [f32; 2],
    scale: f32,
    /// 0–1: how far minor nodes have turned into pills (level of detail).
    pill: f32,
    _pad: [f32; 2],
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Physical pixels per CSS pixel (the browser's `devicePixelRatio`).
    pixel_ratio: f32,
    globals: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    node_pipeline: wgpu::RenderPipeline,
    node_buffer: wgpu::Buffer,
    node_capacity: usize,
    node_count: usize,
    background: [f32; 4],
}

impl Renderer {
    /// Sets up WebGL2 on `target` (in the app, `SurfaceTarget::Canvas`).
    /// `width` and `height` are in physical pixels.
    pub async fn new(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
        pixel_ratio: f32,
    ) -> Result<Self, RendererError> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::GL;
        let instance = wgpu::Instance::new(desc);
        let surface = instance
            .create_surface(target)
            .map_err(|e| err("Couldn't use the canvas for WebGL2", e))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| err("No WebGL2 adapter", e))?;
        // WebGL2 defaults cap textures at 2048 px; raise that to what the
        // adapter supports so large high-DPI canvases still fit.
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("cg-renderer"),
                required_limits: limits,
                ..Default::default()
            })
            .await
            .map_err(|e| err("Couldn't open the WebGL2 device", e))?;

        let caps = surface.get_capabilities(&adapter);
        // Prefer a non-sRGB surface: colors and blending then match CSS exactly.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.has_srgb_suffix())
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| RendererError("The canvas supports no surface format".into()))?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Srgb,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("nodes"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/nodes.wgsl"));
        let node_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("nodes"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(NodeInstance::layout())],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let node_capacity = 64;
        let node_buffer = create_node_buffer(&device, node_capacity);
        let mut renderer = Self {
            surface,
            device,
            queue,
            config,
            pixel_ratio,
            globals,
            bind_group,
            node_pipeline,
            node_buffer,
            node_capacity,
            node_count: 0,
            background: [1.0; 4],
        };
        renderer.resize(width, height, pixel_ratio);
        Ok(renderer)
    }

    /// Call when the canvas's physical size or the device pixel ratio changes.
    pub fn resize(&mut self, width: u32, height: u32, pixel_ratio: f32) {
        let max = self.device.limits().max_texture_dimension_2d;
        self.config.width = width.clamp(1, max);
        self.config.height = height.clamp(1, max);
        self.pixel_ratio = pixel_ratio.max(0.1);
        self.surface.configure(&self.device, &self.config);
    }

    /// Replaces what is drawn. Call it when the scene changes (load, layout,
    /// hover, filters), not every frame.
    pub fn set_scene(&mut self, scene: &Scene) {
        self.background = scene.background;
        let instances: Vec<NodeInstance> = scene.nodes.iter().map(nodes::instance).collect();
        if instances.len() > self.node_capacity {
            self.node_capacity = instances.len().next_power_of_two();
            self.node_buffer = create_node_buffer(&self.device, self.node_capacity);
        }
        if !instances.is_empty() {
            self.queue.write_buffer(&self.node_buffer, 0, bytemuck::cast_slice(&instances));
        }
        self.node_count = instances.len();
    }

    /// Draws one frame of the last scene set. The app calls this only when
    /// something changed.
    pub fn render(&mut self, camera: &Camera) {
        let globals = Globals {
            viewport: [
                self.config.width as f32 / self.pixel_ratio,
                self.config.height as f32 / self.pixel_ratio,
            ],
            center: camera.center,
            scale: camera.scale,
            pill: 0.0,
            _pad: [0.0; 2],
        };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            _ => return,
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let [r, g, b, a] = self.background.map(f64::from);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if self.node_count > 0 {
                pass.set_pipeline(&self.node_pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.node_buffer.slice(..));
                pass.draw(0..6, 0..self.node_count as u32);
            }
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
    }
}

fn create_node_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("nodes"),
        size: (capacity * size_of::<NodeInstance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globals_is_a_multiple_of_16_bytes() {
        // WebGL2 uniform blocks use std140 layout.
        assert_eq!(size_of::<Globals>() % 16, 0);
    }
}
