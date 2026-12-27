//! The graphics card's part: the content under the glass drawn small, blurred, and shown in the
//! surfaces.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use egui::epaint::{ClippedPrimitive, Primitive, textures::TextureFilter, textures::TextureOptions, textures::TextureWrapMode};
use egui::{Color32, Rect, TextureId, Vec2};
use egui_wgpu::{CallbackResources, CallbackTrait, RenderState, Renderer, RendererOptions, ScreenDescriptor, wgpu};

use crate::{BLUR, SATURATION};

/// The content is drawn no larger than this, whatever the window's size.
const MOST: f32 = 2048.0;
/// The blurred picture is this much smaller than the drawn one.
const DOWN: u32 = 4;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// What lies under the glass in one pass.
pub(crate) struct Content {
    id: u64,
    size: Vec2,
    back: Color32,
    meshes: Mutex<Vec<ClippedPrimitive>>,
    textures: Vec<(TextureId, wgpu::Texture, TextureOptions)>,
}

impl Content {
    pub fn new(
        id: u64,
        size: Vec2,
        back: Color32,
        meshes: Vec<ClippedPrimitive>,
        textures: Vec<(TextureId, wgpu::Texture, TextureOptions)>,
    ) -> Content {
        Content { id, size, back, meshes: Mutex::new(meshes), textures }
    }
}

/// The pictures `meshes` use, as the graphics card has them now, and whether one isn't there yet.
pub(crate) fn textures(rs: &RenderState, meshes: &[ClippedPrimitive]) -> (Vec<(TextureId, wgpu::Texture, TextureOptions)>, bool) {
    let mut found: Vec<(TextureId, wgpu::Texture, TextureOptions)> = Vec::new();
    let mut missing = false;
    let renderer = rs.renderer.read();
    for m in meshes {
        let Primitive::Mesh(mesh) = &m.primitive else { continue };
        if found.iter().any(|(id, ..)| *id == mesh.texture_id) {
            continue;
        }
        match renderer.texture(&mesh.texture_id).and_then(|t| Some((t.texture.clone()?, t.options.unwrap_or_default()))) {
            Some((texture, options)) => found.push((mesh.texture_id, texture, options)),
            None => missing = true,
        }
    }
    (found, missing)
}

/// One surface, as egui's renderer meets it.
pub(crate) struct Surface {
    pub slot: Arc<OnceLock<Content>>,
    pub index: usize,
    pub rect: Rect,
    pub radius: f32,
    pub tint: Color32,
    pub alpha: f32,
}

impl CallbackTrait for Surface {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let (Some(content), Some(gpu)) = (self.slot.get(), resources.get_mut::<Gpu>()) else { return Vec::new() };
        gpu.draw(device, queue, encoder, content);
        gpu.place(device, queue, screen, self);
        Vec::new()
    }

    fn paint(&self, info: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, resources: &CallbackResources) {
        let Some(gpu) = resources.get::<Gpu>() else { return };
        let (Some(targets), Some((_, place))) = (&gpu.targets, gpu.places.get(self.index)) else { return };
        // The shader counts in pixels of the whole window, so a surface partly outside it (a panel
        // sliding out) keeps its shape.
        let [w, h] = info.screen_size_px;
        pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
        pass.set_pipeline(&gpu.glass);
        pass.set_bind_group(0, place, &[]);
        pass.set_bind_group(1, &targets.blurred, &[]);
        pass.draw(0..6, 0..1);
    }
}

struct Targets {
    size: [u32; 2],
    content: wgpu::TextureView,
    small: [wgpu::TextureView; 2],
    /// The three steps' inputs: smaller, blurred across, blurred down.
    steps: [(wgpu::BindGroup, wgpu::BindGroup); 3],
    blurred: wgpu::BindGroup,
}

pub(crate) struct Gpu {
    /// egui's own renderer once more, for the content.
    renderer: Renderer,
    known: HashMap<TextureId, (wgpu::Texture, TextureId)>,
    uniform_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    shrink: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    srgb: bool,
    targets: Option<Targets>,
    places: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    /// The pass whose content is drawn.
    drawn: Option<u64>,
}

/// Make the graphics card's part ready, once for each window.
pub(crate) fn install(rs: &RenderState) {
    let mut renderer = rs.renderer.write();
    if renderer.callback_resources.get::<Gpu>().is_none() {
        let gpu = Gpu::new(&rs.device, rs.target_format);
        renderer.callback_resources.insert(gpu);
    }
}

impl Gpu {
    fn new(device: &wgpu::Device, target: wgpu::TextureFormat) -> Gpu {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("krub_glass"),
            source: wgpu::ShaderSource::Wgsl(include_str!("glass.wgsl").into()),
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("krub_glass_uniform"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("krub_glass_texture"),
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
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("krub_glass"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str, vertex: &str, fragment: &str, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Gpu {
            renderer: Renderer::new(device, FORMAT, RendererOptions { dithering: false, ..Default::default() }),
            known: HashMap::new(),
            shrink: pipeline("krub_glass_shrink", "whole", "shrink", FORMAT, None),
            blur: pipeline("krub_glass_blur", "whole", "blur", FORMAT, None),
            glass: pipeline("krub_glass_surface", "place", "glass", target, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
            srgb: target.is_srgb(),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("krub_glass"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            uniform_layout,
            texture_layout,
            targets: None,
            places: Vec::new(),
            drawn: None,
        }
    }

    fn uniform(&self, device: &wgpu::Device, queue: &wgpu::Queue, values: &[f32]) -> (wgpu::Buffer, wgpu::BindGroup) {
        let data = bytes(values);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("krub_glass"),
            size: data.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &data);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("krub_glass"),
            layout: &self.uniform_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        (buffer, group)
    }

    fn input(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("krub_glass"),
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }

    /// Pictures of `size` for the content, and the smaller ones for the blur, `sigma` of its pixels.
    fn targets(&self, device: &wgpu::Device, queue: &wgpu::Queue, size: [u32; 2], sigma: f32) -> Targets {
        let view = |w: u32, h: u32| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("krub_glass"),
                    size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let [w, h] = size;
        let (sw, sh) = (w.div_ceil(DOWN).max(1), h.div_ceil(DOWN).max(1));
        let content = view(w, h);
        let small = [view(sw, sh), view(sw, sh)];
        let step = |x: f32, y: f32, from: &wgpu::TextureView| {
            let (_, group) = self.uniform(device, queue, &[x, y, sigma, 0.0]);
            (group, self.input(device, from))
        };
        let [first, second] = &small;
        let steps = [step(1.0 / w as f32, 1.0 / h as f32, &content), step(1.0 / sw as f32, 0.0, first), step(0.0, 1.0 / sh as f32, second)];
        let blurred = self.input(device, first);
        Targets { size, content, small, steps, blurred }
    }

    /// Draw and blur `content`, once however many surfaces show it.
    fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, content: &Content) {
        if self.drawn == Some(content.id) {
            return;
        }
        self.drawn = Some(content.id);
        let most = MOST.min(device.limits().max_texture_dimension_2d as f32);
        let (w, h) = (content.size.x.max(1.0), content.size.y.max(1.0));
        let scale = (most / w.max(h)).min(1.0);
        let size = [((w * scale).ceil() as u32).max(1), ((h * scale).ceil() as u32).max(1)];
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            self.targets = Some(self.targets(device, queue, size, BLUR * scale / DOWN as f32));
        }

        // The pictures the content uses, under the names this renderer knows them by.
        self.known.retain(|id, (_, mine)| {
            let used = content.textures.iter().any(|(t, ..)| t == id);
            if !used {
                self.renderer.free_texture(mine);
            }
            used
        });
        for (id, texture, options) in &content.textures {
            let same = self.known.get(id).is_some_and(|(t, _)| t == texture);
            if same {
                continue;
            }
            if let Some((_, old)) = self.known.remove(id) {
                self.renderer.free_texture(&old);
            }
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mine = self.renderer.register_native_texture_with_sampler_options(device, &view, sampler(*options));
            self.known.insert(*id, (texture.clone(), mine));
        }
        let mut meshes = std::mem::take(&mut *content.meshes.lock().unwrap_or_else(|e| e.into_inner()));
        meshes.retain_mut(|m| match &mut m.primitive {
            Primitive::Mesh(mesh) => match self.known.get(&mesh.texture_id) {
                Some((_, mine)) => {
                    mesh.texture_id = *mine;
                    true
                }
                None => false,
            },
            Primitive::Callback(_) => false,
        });
        let screen = ScreenDescriptor { size_in_pixels: size, pixels_per_point: scale };
        let _ = self.renderer.update_buffers(device, queue, encoder, &meshes, &screen);

        let Some(targets) = &self.targets else { return };
        let begin = |encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, clear: wgpu::Color| {
            encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("krub_glass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
                        depth_slice: None,
                    })],
                    ..Default::default()
                })
                .forget_lifetime()
        };
        let part = |v: u8| f64::from(v) / 255.0;
        let back = wgpu::Color { r: part(content.back.r()), g: part(content.back.g()), b: part(content.back.b()), a: 1.0 };
        {
            let mut pass = begin(encoder, &targets.content, back);
            self.renderer.render(&mut pass, &meshes, &screen);
        }
        let [first, second] = &targets.small;
        let [shrink, across, down] = &targets.steps;
        for (to, pipeline, (uniform, input)) in [(first, &self.shrink, shrink), (second, &self.blur, across), (first, &self.blur, down)] {
            let mut pass = begin(encoder, to, wgpu::Color::BLACK);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, uniform, &[]);
            pass.set_bind_group(1, input, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Where one surface lies, for its shader.
    fn place(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, screen: &ScreenDescriptor, s: &Surface) {
        let ppp = screen.pixels_per_point;
        let [w, h] = screen.size_in_pixels;
        let part = |v: u8| f32::from(v) / 255.0;
        let values = [
            s.rect.min.x * ppp,
            s.rect.min.y * ppp,
            s.rect.max.x * ppp,
            s.rect.max.y * ppp,
            part(s.tint.r()),
            part(s.tint.g()),
            part(s.tint.b()),
            s.alpha,
            w as f32,
            h as f32,
            s.radius * ppp,
            SATURATION,
            if self.srgb { 1.0 } else { 0.0 },
            0.0,
            0.0,
            0.0,
        ];
        while self.places.len() <= s.index {
            let place = self.uniform(device, queue, &values);
            self.places.push(place);
        }
        if let Some((buffer, _)) = self.places.get(s.index) {
            queue.write_buffer(buffer, 0, &bytes(&values));
        }
    }
}

fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn sampler(options: TextureOptions) -> wgpu::SamplerDescriptor<'static> {
    let filter = |f| match f {
        TextureFilter::Nearest => wgpu::FilterMode::Nearest,
        TextureFilter::Linear => wgpu::FilterMode::Linear,
    };
    let address = match options.wrap_mode {
        TextureWrapMode::ClampToEdge => wgpu::AddressMode::ClampToEdge,
        TextureWrapMode::Repeat => wgpu::AddressMode::Repeat,
        TextureWrapMode::MirroredRepeat => wgpu::AddressMode::MirrorRepeat,
    };
    wgpu::SamplerDescriptor {
        label: Some("krub_glass_content"),
        mag_filter: filter(options.magnification),
        min_filter: filter(options.minification),
        address_mode_u: address,
        address_mode_v: address,
        ..Default::default()
    }
}
