//! Drawing with the graphics card: background, ribbon, sparkles and flat pictures.
use bytemuck::{Pod, Zeroable};
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Globals { pub view: [f32; 4], pub low: [f32; 4], pub high: [f32; 4], pub tint: [f32; 4], pub mode: [f32; 4], pub xs: [f32; 4], pub xs2: [f32; 4] }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Quad { rect: [f32; 4], uv: [f32; 4], c0: [f32; 4], c1: [f32; 4], ex: [f32; 4] }

/// RGBA picture with premultiplied alpha.
#[derive(Clone)]
pub struct Image { pub w: u32, pub h: u32, pub px: Vec<u8> }

pub struct Tex { bind: BindGroup, pub w: f32, pub h: f32 }

/// One frame's list of flat pictures, drawn in order.
#[derive(Default)]
pub struct Batch { quads: Vec<Quad>, tex: Vec<TexId> }
pub type TexId = usize;

#[derive(Clone, Copy)]
pub struct Look { pub c0: [f32; 4], pub c1: [f32; 4], pub radius: f32, pub down: bool, pub light: bool, pub uv: [f32; 4], /** 1 = turned clockwise, more = soft edge of that width */ pub extra: f32 }
impl Look {
    pub fn alpha(a: f32) -> Self { Self::color([1., 1., 1., a]) }
    pub fn color(c: [f32; 4]) -> Self { Self { c0: c, c1: c, radius: 0., down: false, light: false, uv: [0., 0., 1., 1.], extra: 0. } }
}
impl Batch {
    pub fn clear(&mut self) { self.quads.clear(); self.tex.clear(); }
    pub fn add(&mut self, tex: TexId, rect: [f32; 4], l: Look) {
        if l.c0[3] <= 0.002 && l.c1[3] <= 0.002 { return; }
        self.quads.push(Quad { rect, uv: l.uv, c0: l.c0, c1: l.c1, ex: [l.radius, l.down as u8 as f32, l.light as u8 as f32, l.extra] });
        self.tex.push(tex);
    }
}

pub struct Gfx {
    pub device: Device, pub queue: Queue, format: TextureFormat, surface: Option<Surface<'static>>,
    pub size: (u32, u32), msaa: TextureView, globals: Buffer, gbind: BindGroup, quads: Buffer, quad_room: usize,
    bg: RenderPipeline, wave: RenderPipeline, spark: RenderPipeline, quad: RenderPipeline,
    tl: BindGroupLayout, smp: Sampler, tex: Vec<Option<Tex>>, free: Vec<TexId>, pub adapter: String,
}
pub const WHITE: TexId = 0;

fn msaa_view(d: &Device, f: TextureFormat, s: (u32, u32)) -> TextureView {
    d.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: s.0, height: s.1, depth_or_array_layers: 1 }, mip_level_count: 1,
        sample_count: 4, dimension: TextureDimension::D2, format: f, usage: TextureUsages::RENDER_ATTACHMENT, view_formats: &[], texture_binding_view_dimension: None }).create_view(&Default::default())
}

impl Gfx {
    pub fn new(window: Option<std::sync::Arc<winit::window::Window>>, size: (u32, u32)) -> Result<Self, String> {
        Self::with(window.clone(), size, Backends::DX12).or_else(|_| Self::with(window, size, Backends::VULKAN))
    }
    fn with(window: Option<std::sync::Arc<winit::window::Window>>, size: (u32, u32), backends: Backends) -> Result<Self, String> {
        let mut id = InstanceDescriptor::new_without_display_handle(); id.backends = backends;
        let inst = Instance::new(id);
        let surface = match window { Some(w) => Some(inst.create_surface(w).map_err(|e| e.to_string())?), None => None };
        let ad = pollster::block_on(inst.request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, compatible_surface: surface.as_ref(), ..Default::default() })).map_err(|e| e.to_string())?;
        let (device, queue) = pollster::block_on(ad.request_device(&Default::default())).map_err(|e| e.to_string())?;
        // plain 8 bit without conversion: colours blend the way old consoles did it
        let format = match &surface { Some(s) => { let c = s.get_capabilities(&ad); c.formats.iter().copied().find(|f| matches!(f, TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm)).unwrap_or(c.formats[0]) } None => TextureFormat::Rgba8Unorm };
        let sh = device.create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(include_str!("shader.wgsl").into()) });
        let gl = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }] });
        let tl = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[
            BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None },
            BindGroupLayoutEntry { binding: 1, visibility: ShaderStages::FRAGMENT, ty: BindingType::Sampler(SamplerBindingType::Filtering), count: None }] });
        let globals = device.create_buffer(&BufferDescriptor { label: None, size: size_of::<Globals>() as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let gbind = device.create_bind_group(&BindGroupDescriptor { label: None, layout: &gl, entries: &[BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }] });
        let l1 = device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&gl)], immediate_size: 0 });
        let l2 = device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&gl), Some(&tl)], immediate_size: 0 });
        let pre = BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let attrs = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
        let pipe = |vs: &str, fs: &str, layout: &PipelineLayout, blend: Option<BlendState>, samples: u32, inst: bool, top: PrimitiveTopology| {
            let vb = [VertexBufferLayout { array_stride: 80, step_mode: VertexStepMode::Instance, attributes: &attrs }.into()];
            device.create_render_pipeline(&RenderPipelineDescriptor { label: None, layout: Some(layout),
                vertex: VertexState { module: &sh, entry_point: Some(vs), compilation_options: Default::default(), buffers: if inst { &vb } else { &[] } },
                primitive: PrimitiveState { topology: top, ..Default::default() }, depth_stencil: None,
                multisample: MultisampleState { count: samples, ..Default::default() },
                fragment: Some(FragmentState { module: &sh, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format, blend, write_mask: ColorWrites::ALL })] }),
                multiview_mask: None, cache: None })
        };
        use PrimitiveTopology::*;
        let bg = pipe("bg_vs", "bg_fs", &l1, None, 4, false, TriangleList);
        let wave = pipe("wave_vs", "wave_fs", &l1, Some(pre), 4, false, TriangleList);
        let spark = pipe("spark_vs", "spark_fs", &l1, Some(pre), 4, false, TriangleList);
        let quad = pipe("quad_vs", "quad_fs", &l2, Some(pre), 1, true, TriangleStrip);
        let smp = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, ..Default::default() });
        let quads = Self::quad_buf(&device, 512);
        let mut g = Self { msaa: msaa_view(&device, format, size), format, surface, size, globals, gbind, quads, quad_room: 512, bg, wave, spark, quad, tl, smp, tex: vec![], free: vec![], adapter: format!("{} ({:?})", ad.get_info().name, ad.get_info().backend), device, queue };
        g.load(&Image { w: 1, h: 1, px: vec![255; 4] }, false);
        g.configure();
        Ok(g)
    }
    fn quad_buf(d: &Device, n: usize) -> Buffer { d.create_buffer(&BufferDescriptor { label: None, size: n as u64 * 80, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false }) }
    fn configure(&self) {
        if let Some(s) = &self.surface {
            s.configure(&self.device, &SurfaceConfiguration { usage: TextureUsages::RENDER_ATTACHMENT, format: self.format, color_space: Default::default(), width: self.size.0, height: self.size.1,
                present_mode: PresentMode::Fifo, desired_maximum_frame_latency: 2, alpha_mode: CompositeAlphaMode::Auto, view_formats: vec![] });
        }
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 || (w, h) == self.size { return; }
        self.size = (w, h); self.msaa = msaa_view(&self.device, self.format, self.size); self.configure();
    }
    pub fn get(&self, id: TexId) -> (f32, f32) { self.tex[id].as_ref().map_or((1., 1.), |t| (t.w, t.h)) }
    pub fn drop_tex(&mut self, id: TexId) { if id != WHITE && self.tex[id].take().is_some() { self.free.push(id); } }
    pub fn load(&mut self, im: &Image, mips: bool) -> TexId {
        let n = if mips { 32 - im.w.max(im.h).leading_zeros() } else { 1 };
        let t = self.device.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: im.w, height: im.h, depth_or_array_layers: 1 }, mip_level_count: n, sample_count: 1,
            dimension: TextureDimension::D2, format: TextureFormat::Rgba8Unorm, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
        let mut cur = im.clone();
        for level in 0..n {
            self.queue.write_texture(TexelCopyTextureInfo { texture: &t, mip_level: level, origin: Origin3d::ZERO, aspect: TextureAspect::All }, &cur.px,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(cur.w * 4), rows_per_image: None }, Extent3d { width: cur.w, height: cur.h, depth_or_array_layers: 1 });
            if level + 1 < n { cur = half(&cur); }
        }
        let bind = self.device.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.tl, entries: &[
            BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&t.create_view(&Default::default())) }, BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&self.smp) }] });
        let tex = Some(Tex { bind, w: im.w as f32, h: im.h as f32 });
        if let Some(i) = self.free.pop() { self.tex[i] = tex; i } else { self.tex.push(tex); self.tex.len() - 1 }
    }
    /// Height of the menu in pixels. Windows narrower than 16:10 get bars above and below, because the menus need that much width.
    pub fn tall(&self) -> f32 { (self.size.1 as f32).min(self.size.0 as f32 / 1.6) }
    fn draw(&mut self, view: &TextureView, g: &Globals, b: &Batch, sparks: bool) {
        let (wide, tall) = (self.size.0 as f32, self.tall()); let top = ((self.size.1 as f32 - tall) / 2.).floor();
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(g));
        if b.quads.len() > self.quad_room { self.quad_room = b.quads.len() * 2; self.quads = Self::quad_buf(&self.device, self.quad_room); }
        if !b.quads.is_empty() { self.queue.write_buffer(&self.quads, 0, bytemuck::cast_slice(&b.quads)); }
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { color_attachments: &[Some(RenderPassColorAttachment { view: &self.msaa, depth_slice: None, resolve_target: Some(view),
                ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Discard } })], ..Default::default() });
            p.set_viewport(0., top, wide, tall, 0., 1.); p.set_bind_group(0, &self.gbind, &[]);
            p.set_pipeline(&self.bg); p.draw(0..3, 0..1);
            if g.view[3] > 0.003 {
                p.set_pipeline(&self.wave); p.draw(0..150 * 26 * 6, 0..5);
                if sparks { p.set_pipeline(&self.spark); p.draw(0..3, 0..300); }
            }
        }
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { color_attachments: &[Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None,
                ops: Operations { load: LoadOp::Load, store: StoreOp::Store } })], ..Default::default() });
            p.set_viewport(0., top, wide, tall, 0., 1.); p.set_bind_group(0, &self.gbind, &[]); p.set_pipeline(&self.quad); p.set_vertex_buffer(0, self.quads.slice(..));
            let mut i = 0;
            while i < b.tex.len() {
                let mut e = i + 1; while e < b.tex.len() && b.tex[e] == b.tex[i] { e += 1; }
                if let Some(t) = &self.tex[b.tex[i]] { p.set_bind_group(1, &t.bind, &[]); p.draw(0..4, i as u32..e as u32); }
                i = e;
            }
        }
        self.queue.submit([enc.finish()]);
    }
    /// Draws to the window. False = nothing could be shown right now.
    pub fn frame(&mut self, g: &Globals, b: &Batch, sparks: bool) -> bool {
        let t = match self.surface.as_ref().unwrap().get_current_texture() {
            CurrentSurfaceTexture::Success(t) | CurrentSurfaceTexture::Suboptimal(t) => t,
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => return false,
            _ => { self.configure(); return false; }
        };
        let v = t.texture.create_view(&Default::default());
        self.draw(&v, g, b, sparks); self.queue.present(t); true
    }
    /// Draws into a picture, without any window (used for tests).
    pub fn picture(&mut self, g: &Globals, b: &Batch, sparks: bool) -> Image {
        let (w, h) = self.size; let row = (w * 4).div_ceil(256) * 256; let ext = Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let t = self.device.create_texture(&TextureDescriptor { label: None, size: ext, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: self.format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None });
        self.draw(&t.create_view(&Default::default()), g, b, sparks);
        let buf = self.device.create_buffer(&BufferDescriptor { label: None, size: (row * h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(TexelCopyTextureInfo { texture: &t, mip_level: 0, origin: Origin3d::ZERO, aspect: TextureAspect::All },
            TexelCopyBufferInfo { buffer: &buf, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, ext);
        self.queue.submit([enc.finish()]);
        buf.map_async(MapMode::Read, .., |r| r.unwrap());
        self.device.poll(PollType::Wait { submission_index: None, timeout: None }).unwrap();
        let d = buf.get_mapped_range(..).unwrap(); let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as usize { let o = y * row as usize; px.extend_from_slice(&d[o..o + w as usize * 4]); }
        Image { w, h, px }
    }
}

fn half(a: &Image) -> Image {
    let (w, h) = ((a.w / 2).max(1), (a.h / 2).max(1)); let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h { for x in 0..w { for c in 0..4 {
        let mut s = 0u32;
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let (sx, sy) = ((x * 2 + dx).min(a.w - 1), (y * 2 + dy).min(a.h - 1)); s += a.px[((sy * a.w + sx) * 4 + c) as usize] as u32; }
        px.push((s / 4) as u8);
    } } }
    Image { w, h, px }
}
