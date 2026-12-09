//! Draws a `Scene` with wgpu on its WebGL2 backend. Knows nothing about
//! Markdown or history: the app builds the `Scene`. See `docs/features/renderer.md`.

mod camera;
pub mod edges;
pub mod lod;
mod nodes;
mod pick;
mod scene;
mod segments;
pub mod text;

pub use camera::{Camera, FRAME_SCALE_MAX, FLY_MS, Flight, OVERLAY_FLY_MS, SCALE_MAX, SCALE_MIN};
pub use nodes::{NodeInstance, hex};
pub use pick::{EDGE_HIT_PX, Hit, Picker};
pub use scene::{Emphasis, NodeKind, Rect, Scene, SceneEdge, SceneNode, SceneWhisker, Strength};
pub use segments::Gridline;
pub use text::{TextRenderer, platform_text};

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

use bytemuck::{Pod, Zeroable};
use edges::EdgeVertex;
use segments::SegmentInstance;
use text::{Atlas, GlyphInstance, PlacedTitle, TitleLayout, Weight};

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

/// Must match `Globals` in `shaders/common.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    viewport: [f32; 2],
    center: [f32; 2],
    scale: f32,
    /// 0–1: how far minor nodes have turned into pills (level of detail).
    pill: f32,
    pixel_ratio: f32,
    /// The atlas level the glyph quads were built for.
    text_level: f32,
}

/// A vertex buffer that grows to fit what is written to it.
struct GrowBuffer {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: wgpu::Buffer,
    capacity: u64,
    /// Number of items last written.
    len: u32,
}

impl GrowBuffer {
    fn new(device: &wgpu::Device, label: &'static str) -> Self {
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        let capacity = 4096;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: capacity, usage, mapped_at_creation: false });
        GrowBuffer { label, usage, buffer, capacity, len: 0 }
    }

    fn write<T: Pod>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, items: &[T]) {
        let bytes: &[u8] = bytemuck::cast_slice(items);
        if bytes.len() as u64 > self.capacity {
            self.capacity = (bytes.len() as u64).next_power_of_two();
            self.buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: self.capacity,
                usage: self.usage,
                mapped_at_creation: false,
            });
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytes);
        }
        self.len = items.len() as u32;
    }
}

/// The glyph atlas on the GPU, and the titles that use it.
struct TextState {
    backend: Box<dyn TextRenderer>,
    /// Every (glyph, weight) in the atlas.
    glyphs: BTreeSet<(char, Weight)>,
    atlas: Option<Atlas>,
    bind_group: Option<wgpu::BindGroup>,
    layouts: HashMap<(String, Weight), TitleLayout>,
    titles: Vec<PlacedTitle>,
    /// The level the glyph buffer was built for; 0 when it must be rebuilt.
    built_level: u32,
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Physical pixels per CSS pixel (the browser's `devicePixelRatio`).
    pixel_ratio: f32,
    globals: wgpu::Buffer,
    globals_bind_group: wgpu::BindGroup,
    atlas_layout: wgpu::BindGroupLayout,
    atlas_sampler: wgpu::Sampler,
    segment_pipeline: wgpu::RenderPipeline,
    edge_pipeline: wgpu::RenderPipeline,
    node_pipeline: wgpu::RenderPipeline,
    text_pipeline: wgpu::RenderPipeline,
    gridlines: GrowBuffer,
    whiskers: GrowBuffer,
    edges: GrowBuffer,
    nodes: GrowBuffer,
    glyphs: GrowBuffer,
    text: TextState,
    background: [f32; 4],
}

impl Renderer {
    /// Sets up WebGL2 on `target` (in the app, `SurfaceTarget::Canvas`).
    /// `width` and `height` are in physical pixels. `text` measures and
    /// rasterizes titles ([`platform_text`]).
    pub async fn new(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
        pixel_ratio: f32,
        text: Box<dyn TextRenderer>,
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
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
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
        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let atlas_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atlas"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let pipelines = Pipelines { device: &device, format, globals: &globals_layout };
        let segment_pipeline = pipelines.build(
            "segments",
            include_str!("shaders/segments.wgsl"),
            &[],
            SegmentInstance::layout(),
            wgpu::PrimitiveTopology::TriangleList,
        );
        let edge_pipeline = pipelines.build(
            "edges",
            include_str!("shaders/edges.wgsl"),
            &[],
            EdgeVertex::layout(),
            wgpu::PrimitiveTopology::TriangleList,
        );
        let node_pipeline = pipelines.build(
            "nodes",
            include_str!("shaders/nodes.wgsl"),
            &[],
            NodeInstance::layout(),
            wgpu::PrimitiveTopology::TriangleList,
        );
        let text_pipeline = pipelines.build(
            "text",
            include_str!("shaders/text.wgsl"),
            &[&atlas_layout],
            GlyphInstance::layout(),
            wgpu::PrimitiveTopology::TriangleList,
        );

        let mut renderer = Self {
            gridlines: GrowBuffer::new(&device, "gridlines"),
            whiskers: GrowBuffer::new(&device, "whiskers"),
            edges: GrowBuffer::new(&device, "edges"),
            nodes: GrowBuffer::new(&device, "nodes"),
            glyphs: GrowBuffer::new(&device, "glyphs"),
            surface,
            device,
            queue,
            config,
            pixel_ratio,
            globals,
            globals_bind_group,
            atlas_layout,
            atlas_sampler,
            segment_pipeline,
            edge_pipeline,
            node_pipeline,
            text_pipeline,
            text: TextState {
                backend: text,
                glyphs: BTreeSet::new(),
                atlas: None,
                bind_group: None,
                layouts: HashMap::new(),
                titles: Vec::new(),
                built_level: 0,
            },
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
        self.whiskers.write(&self.device, &self.queue, &segments::whiskers(scene));
        let paths = edges::edge_paths(scene);
        self.edges.write(&self.device, &self.queue, &edges::tessellate(scene, &paths));
        let instances: Vec<NodeInstance> = scene.nodes.iter().map(nodes::instance).collect();
        self.nodes.write(&self.device, &self.queue, &instances);
        self.set_titles(scene);
    }

    /// Whether node `i`'s title was cut short with "…" in the last scene.
    pub fn title_truncated(&self, i: usize) -> bool {
        self.text.titles.get(i).is_some_and(|t| t.layout.truncated)
    }

    fn set_titles(&mut self, scene: &Scene) {
        let t = &mut self.text;
        t.titles.clear();
        let mut missing = false;
        for node in &scene.nodes {
            let weight = match node.kind {
                NodeKind::Major => Weight::Bold,
                NodeKind::Minor => Weight::Regular,
            };
            let max_width = node.size[0] - 2.0 * text::TITLE_PAD_X;
            let layout = t
                .layouts
                .entry((node.title.clone(), weight))
                .or_insert_with(|| text::layout_title(t.backend.as_mut(), &node.title, weight, max_width))
                .clone();
            for line in &layout.lines {
                for &(c, _) in &line.glyphs {
                    missing |= t.glyphs.insert((c, weight));
                }
            }
            let style = nodes::style(node);
            let color = [style.title[0], style.title[1], style.title[2], style.title[3] * style.opacity];
            t.titles.push(PlacedTitle { layout, weight, center: node.center, color, minor: node.kind == NodeKind::Minor });
        }
        if missing || t.atlas.is_none() {
            self.rebuild_atlas();
        }
        self.text.built_level = 0;
    }

    /// Draws every known glyph into a new atlas texture, with mipmaps.
    fn rebuild_atlas(&mut self) {
        let max = self.device.limits().max_texture_dimension_2d;
        let atlas = Atlas::build(self.text.backend.as_mut(), &self.text.glyphs, max);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 },
            mip_level_count: text::MIP_LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2),
        });
        let levels = std::iter::once((atlas.width, atlas.height, atlas.pixels.clone()))
            .chain(text::mipmaps(&atlas.pixels, atlas.width, atlas.height, text::MIP_LEVELS));
        for (mip, (w, h, pixels)) in levels.enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &pixels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        let view = texture.create_view(&Default::default());
        self.text.bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atlas"),
            layout: &self.atlas_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.atlas_sampler) },
            ],
        }));
        self.text.atlas = Some(atlas);
    }

    /// Draws one frame of the last scene set, with time `gridlines` under it
    /// (empty in free mode). The app calls this only when something changed.
    pub fn render(&mut self, camera: &Camera, gridlines: &[Gridline]) {
        let level = self.text.atlas.as_ref().map_or(1, |a| a.level_for(camera.scale * self.pixel_ratio));
        if level != self.text.built_level
            && let Some(atlas) = &self.text.atlas
        {
            let quads = text::glyph_instances(&self.text.titles, atlas, level);
            self.glyphs.write(&self.device, &self.queue, &quads);
            self.text.built_level = level;
        }

        let viewport = [self.config.width as f32 / self.pixel_ratio, self.config.height as f32 / self.pixel_ratio];
        let lines = segments::gridlines(gridlines, camera.visible(viewport));
        self.gridlines.write(&self.device, &self.queue, &lines);
        let globals = Globals {
            viewport,
            center: camera.center,
            scale: camera.scale,
            pill: lod::pill_amount(camera.scale),
            pixel_ratio: self.pixel_ratio,
            text_level: level as f32,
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
            pass.set_bind_group(0, &self.globals_bind_group, &[]);
            if self.gridlines.len > 0 {
                pass.set_pipeline(&self.segment_pipeline);
                pass.set_vertex_buffer(0, self.gridlines.buffer.slice(..));
                pass.draw(0..6, 0..self.gridlines.len);
            }
            if self.whiskers.len > 0 {
                pass.set_pipeline(&self.segment_pipeline);
                pass.set_vertex_buffer(0, self.whiskers.buffer.slice(..));
                pass.draw(0..6, 0..self.whiskers.len);
            }
            if self.edges.len > 0 {
                pass.set_pipeline(&self.edge_pipeline);
                pass.set_vertex_buffer(0, self.edges.buffer.slice(..));
                pass.draw(0..self.edges.len, 0..1);
            }
            if self.nodes.len > 0 {
                pass.set_pipeline(&self.node_pipeline);
                pass.set_vertex_buffer(0, self.nodes.buffer.slice(..));
                pass.draw(0..6, 0..self.nodes.len);
            }
            if self.glyphs.len > 0
                && let Some(atlas) = &self.text.bind_group
            {
                pass.set_pipeline(&self.text_pipeline);
                pass.set_bind_group(1, atlas, &[]);
                pass.set_vertex_buffer(0, self.glyphs.buffer.slice(..));
                pass.draw(0..6, 0..self.glyphs.len);
            }
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
    }
}

/// Builds the render pipelines, which all share the globals and blending.
struct Pipelines<'a> {
    device: &'a wgpu::Device,
    format: wgpu::TextureFormat,
    globals: &'a wgpu::BindGroupLayout,
}

impl Pipelines<'_> {
    /// `body` is a shader from `shaders/`; `common.wgsl` is prepended.
    fn build(
        &self,
        label: &str,
        body: &str,
        extra_groups: &[&wgpu::BindGroupLayout],
        buffer: wgpu::VertexBufferLayout<'static>,
        topology: wgpu::PrimitiveTopology,
    ) -> wgpu::RenderPipeline {
        let source = format!("{}\n{body}", include_str!("shaders/common.wgsl"));
        let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(source)),
        });
        let groups: Vec<Option<&wgpu::BindGroupLayout>> =
            std::iter::once(self.globals).chain(extra_groups.iter().copied()).map(Some).collect();
        let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(buffer)],
            },
            primitive: wgpu::PrimitiveState { topology, ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globals_is_a_multiple_of_16_bytes() {
        // WebGL2 uniform blocks use std140 layout.
        assert_eq!(size_of::<Globals>() % 16, 0);
    }

    #[test]
    fn instance_strides_match_attributes() {
        let last = GlyphInstance::ATTRIBUTES.last().unwrap();
        assert_eq!(size_of::<GlyphInstance>() as u64, last.offset + last.format.size());
    }
}
