//! The 3D renderer: collects a frame's boxes and blobs into big buffers, then
//! draws them with a handful of draw calls (one per material).
//!
//! High graphics:
//!   1. the scene upside down, half size  -> what wet roads and polished floors mirror
//!   2. the scene (textures, bumps, up to 24 lights), anti-aliased
//!   3. whatever glows, blurred twice (tight and wide)
//!   4. all of it added up on screen
//!
//! Low graphics: only step 2 with fewer lights, straight to the screen.
use super::textures::{self, Tex};
use crate::math::{Color, Mat3, Vec3};
use macroquad::math::{vec3, Mat4};
use macroquad::miniquad::*;

/// How a vertex takes light (`nrm.w` in the shader).
const KIND_LIT: f32 = 0.0;
pub const KIND_GLOW: f32 = 1.0;
pub const KIND_SKY: f32 = 2.0;
pub const KIND_FLAT: f32 = 3.0;

const LIGHTS_HIGH: usize = 24;
const LIGHTS_LOW: usize = 8;
const FOG: Color = Color::rgb(0.07, 0.03, 0.14);

#[repr(C)]
#[derive(Clone, Copy)]
struct Vert {
    pos: [f32; 3],
    uv: [f32; 2],
    nrm: [f32; 4],
    col: [u8; 4],
}

#[derive(Default)]
struct Batch {
    v: Vec<Vert>,
    i: Vec<u32>,
}

/// One material's (or the see-through things') share of the frame's index buffer.
#[derive(Clone, Copy, Default)]
struct Range {
    start: usize,
    len: usize,
}

const LAYERS: usize = 2; // the world, and what you hold (never mirrored, never inside a wall)
const SOFT: usize = Tex::ALL.len();
const SLOTS: usize = SOFT + 1;

#[repr(C)]
struct WorldUniforms<const N: usize> {
    mvp: Mat4,
    cam: [f32; 4],
    fog: [f32; 4],
    screen: [f32; 4],
    surface: [f32; 4],
    lights: [[f32; 4]; N],
    tints: [[f32; 4]; N],
}

/// The screen-sized pictures high graphics needs; remade when the window changes size.
struct Targets {
    size: (u32, u32),
    scene: RenderPass,
    scene_tex: TextureId,
    extra: Vec<TextureId>,
    mirror: RenderPass,
    mirror_tex: TextureId,
    /// near a/b, far a/b
    blur: [(RenderPass, TextureId, (u32, u32)); 4],
}

struct High {
    world: Pipeline,
    mirror: Pipeline,
    blur: Pipeline,
    finish: Pipeline,
}

pub struct Gfx {
    low: Pipeline,
    soft: Pipeline,
    /// None if this computer can't do it.
    high: Option<High>,
    targets: Option<Targets>,
    textures: Vec<TextureId>,
    vbuf: (BufferId, usize),
    ibuf: (BufferId, usize),
    quad: (BufferId, BufferId),
    batches: Vec<Batch>,
    layer: usize,
    lights: Vec<(Vec3, f32, Color)>,
    pub want_low: bool,
    cam: Vec3,
    view: [Mat4; LAYERS],
    planes: [[f32; 4]; 5],
    indoors: bool,
}

const MAX_LIGHT_SETS: usize = 512;

fn attributes() -> [VertexAttribute; 4] {
    [
        VertexAttribute::new("pos", VertexFormat::Float3),
        VertexAttribute::new("uv", VertexFormat::Float2),
        VertexAttribute::new("nrm", VertexFormat::Float4),
        VertexAttribute::new("col", VertexFormat::Byte4),
    ]
}

fn shader(ctx: &mut dyn RenderingBackend, vert: &str, frag: &str, images: &[&str], uniforms: Vec<UniformDesc>) -> Option<ShaderId> {
    let (vertex, fragment) = (format!("#version 100\n{vert}"), format!("#version 100\n{frag}"));
    let meta = ShaderMeta { images: images.iter().map(|s| (*s).to_owned()).collect(), uniforms: UniformBlockLayout { uniforms } };
    match ctx.new_shader(ShaderSource::Glsl { vertex: &vertex, fragment: &fragment }, meta) {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("shader: {e}");
            None
        }
    }
}

fn world_pipeline(ctx: &mut dyn RenderingBackend, defines: &str, lights: usize) -> Option<Pipeline> {
    let frag = format!("#define LIGHTS {lights}\n{defines}\n{}", include_str!("world.frag"));
    let uniforms = vec![
        UniformDesc::new("mvp", UniformType::Mat4),
        UniformDesc::new("cam", UniformType::Float4),
        UniformDesc::new("fog", UniformType::Float4),
        UniformDesc::new("screen", UniformType::Float4),
        UniformDesc::new("surface", UniformType::Float4),
        UniformDesc::new("lights", UniformType::Float4).array(lights),
        UniformDesc::new("tints", UniformType::Float4).array(lights),
    ];
    let s = shader(ctx, include_str!("world.vert"), &frag, &["tex", "mirror"], uniforms)?;
    let params = PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, ..Default::default() };
    Some(ctx.new_pipeline(&[BufferLayout::default()], &attributes(), s, params))
}

fn screen_pipeline(ctx: &mut dyn RenderingBackend, frag: &str, images: &[&str], uniforms: Vec<UniformDesc>) -> Option<Pipeline> {
    let s = shader(ctx, include_str!("screen.vert"), frag, images, uniforms)?;
    Some(ctx.new_pipeline(&[BufferLayout::default()], &[VertexAttribute::new("pos", VertexFormat::Float2)], s, PipelineParams::default()))
}

fn target(ctx: &mut dyn RenderingBackend, (width, height): (u32, u32), format: TextureFormat, sample_count: i32) -> TextureId {
    ctx.new_render_texture(TextureParams {
        format,
        width,
        height,
        sample_count,
        wrap: TextureWrap::Clamp,
        min_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        ..Default::default()
    })
}

impl Targets {
    fn new(ctx: &mut dyn RenderingBackend, size: (u32, u32)) -> Targets {
        let scene_tex = target(ctx, size, TextureFormat::RGBA8, 1);
        let (scene, extra) = if ctx.info().features.resolve_attachments {
            let colour = target(ctx, size, TextureFormat::RGBA8, 4);
            let depth = target(ctx, size, TextureFormat::Depth32, 4);
            (ctx.new_render_pass_mrt(&[colour], Some(&[scene_tex]), Some(depth)), vec![scene_tex])
        } else {
            let depth = target(ctx, size, TextureFormat::Depth32, 1);
            (ctx.new_render_pass(scene_tex, Some(depth)), vec![])
        };
        let part = |k: u32| ((size.0 / k).max(1), (size.1 / k).max(1));
        let mirror_tex = target(ctx, part(2), TextureFormat::RGBA8, 1);
        let mirror_depth = target(ctx, part(2), TextureFormat::Depth32, 1);
        let mirror = ctx.new_render_pass(mirror_tex, Some(mirror_depth));
        let blur = [4, 4, 12, 12].map(|k| {
            let tex = target(ctx, part(k), TextureFormat::RGBA8, 1);
            (ctx.new_render_pass(tex, None), tex, part(k))
        });
        Targets { size, scene, scene_tex, extra, mirror, mirror_tex, blur }
    }

    /// Deleting a pass deletes the pictures attached to it.
    fn delete(self, ctx: &mut dyn RenderingBackend) {
        ctx.delete_render_pass(self.scene);
        ctx.delete_render_pass(self.mirror);
        self.blur.iter().for_each(|b| ctx.delete_render_pass(b.0));
        self.extra.iter().for_each(|t| ctx.delete_texture(*t));
    }
}

/// Your own picture for this material, if there is one.
fn own_picture(tex: Tex) -> Option<Vec<u8>> {
    use std::io::Read;
    let file = crate::save::data_dir()?.join("clownpunk").join("textures").join(format!("{}.png", tex.label()));
    let mut bytes = Vec::new();
    std::fs::File::open(&file).ok()?.take(32 << 20).read_to_end(&mut bytes).ok()?;
    let img = macroquad::texture::Image::from_file_with_format(&bytes, None);
    let made = img.ok().and_then(|i| textures::from_picture(&i.bytes, i.width as usize, i.height as usize));
    if made.is_none() {
        eprintln!("can't use {} (is it a PNG?)", file.display());
    }
    made
}

/// Make room for `need` things in a buffer, growing it in big steps.
fn fit<T>(ctx: &mut dyn RenderingBackend, buf: &mut (BufferId, usize), kind: BufferType, need: usize) {
    if need > buf.1 {
        ctx.delete_buffer(buf.0);
        let room = need.next_power_of_two();
        *buf = (ctx.new_buffer(kind, BufferUsage::Stream, BufferSource::empty::<T>(room)), room);
    }
}

impl Gfx {
    pub fn new(ctx: &mut dyn RenderingBackend) -> Gfx {
        let low = world_pipeline(ctx, "", LIGHTS_LOW).expect("this graphics driver can't compile the basic shader");
        let soft_shader = shader(ctx, include_str!("world.vert"), include_str!("soft.frag"), &[], vec![UniformDesc::new("mvp", UniformType::Mat4)]).expect("this graphics driver can't compile the basic shader");
        let over = BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
        let soft = ctx.new_pipeline(
            &[BufferLayout::default()],
            &attributes(),
            soft_shader,
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                color_blend: Some(over),
                // The alpha channel says how much a pixel glows; leave it be.
                alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One)),
                ..Default::default()
            },
        );
        let mut high = || {
            Some(High {
                world: world_pipeline(ctx, "#define HIGH", LIGHTS_HIGH)?,
                mirror: world_pipeline(ctx, "#define MIRROR", LIGHTS_LOW)?,
                blur: screen_pipeline(ctx, include_str!("blur.frag"), &["tex"], vec![UniformDesc::new("dir", UniformType::Float4)])?,
                finish: screen_pipeline(ctx, include_str!("finish.frag"), &["tex", "near_glow", "far_glow"], vec![])?,
            })
        };
        let high = high();
        let textures = Tex::ALL
            .iter()
            .map(|t| {
                let bytes = own_picture(*t).unwrap_or_else(|| textures::paint(*t));
                let id = ctx.new_texture_from_data_and_format(
                    &bytes,
                    TextureParams {
                        width: textures::SIZE as u32,
                        height: textures::SIZE as u32,
                        wrap: TextureWrap::Repeat,
                        min_filter: FilterMode::Linear,
                        mag_filter: FilterMode::Linear,
                        mipmap_filter: MipmapFilterMode::Linear,
                        allocate_mipmaps: true,
                        ..Default::default()
                    },
                );
                ctx.texture_generate_mipmaps(id);
                id
            })
            .collect();
        let corners: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        let order: [u16; 6] = [0, 1, 2, 0, 2, 3];
        Gfx {
            low,
            soft,
            high,
            targets: None,
            textures,
            vbuf: (ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<Vert>(1 << 16)), 1 << 16),
            ibuf: (ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Stream, BufferSource::empty::<u32>(1 << 17)), 1 << 17),
            quad: (
                ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&corners)),
                ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&order)),
            ),
            batches: (0..LAYERS * SLOTS).map(|_| Batch::default()).collect(),
            layer: 0,
            lights: Vec::new(),
            want_low: false,
            cam: Vec3::ZERO,
            view: [Mat4::IDENTITY; LAYERS],
            planes: [[0.0; 4]; 5],
            indoors: false,
        }
    }

    /// Start collecting a frame. `view` has the world's camera and the one for
    /// what you hold.
    pub fn begin(&mut self, cam: Vec3, view: [Mat4; LAYERS], indoors: bool) {
        for b in &mut self.batches {
            b.v.clear();
            b.i.clear();
        }
        self.lights.clear();
        self.layer = 0;
        (self.cam, self.view, self.indoors) = (cam, view, indoors);
        // Left, right, bottom, top and near planes, to skip what's out of sight.
        let r = |i: usize| view[0].row(i);
        self.planes = [r(3) + r(0), r(3) - r(0), r(3) + r(1), r(3) - r(1), r(3) + r(2)].map(|p| (p / p.truncate().length()).to_array());
    }

    /// From here on: things in your hands.
    pub fn hands(&mut self) {
        self.layer = 1;
    }

    pub fn add_light(&mut self, at: Vec3, reach: f32, color: Color) {
        if self.lights.len() < MAX_LIGHT_SETS {
            self.lights.push((at, reach, color));
        }
    }

    /// Could a ball here be on screen, straight or in the mirror?
    fn in_sight(&self, c: Vec3, r: f32) -> bool {
        let seen = |y: f32| self.planes.iter().all(|p| p[0] * c.x + p[1] * y + p[2] * c.z + p[3] > -r);
        self.layer == 1 || seen(c.y) || seen(-c.y)
    }

    fn vert(p: Vec3, uv: [f32; 2], n: Vec3, kind: f32, c: Color) -> Vert {
        let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
        Vert { pos: [p.x, p.y, p.z], uv, nrm: [n.x, n.y, n.z, kind], col: [b(c.r), b(c.g), b(c.b), b(c.a)] }
    }

    pub fn boxy(&mut self, center: Vec3, size: Vec3, rot: &Mat3, color: Color, tex: Tex, kind: f32) {
        let h = size * 0.5;
        if !self.in_sight(center, h.len()) {
            return;
        }
        let per_metre = 1.0 / tex.look().metres;
        let b = &mut self.batches[self.layer * SLOTS + tex as usize];
        let axes = [(rot.x, h.x), (rot.y, h.y), (rot.z, h.z)];
        for f in 0..6 {
            let (n, hn) = axes[f / 2];
            let n = if f % 2 == 0 { n } else { -n };
            let ((u, hu), (v, hv)) = (axes[(f / 2 + 1) % 3], axes[(f / 2 + 2) % 3]);
            let base = b.v.len() as u32;
            for (su, sv) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
                let p = center + n * hn + u * (hu * su) + v * (hv * sv);
                b.v.push(Self::vert(p, box_uv(p, n, per_metre), n, kind, color));
            }
            b.i.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    /// One flat rectangle, half-sizes `u` and `v`, seen from either side.
    pub fn panel(&mut self, center: Vec3, u: Vec3, v: Vec3, color: Color, tex: Tex, kind: f32) {
        if !self.in_sight(center, u.len() + v.len()) {
            return;
        }
        let mut n = u.cross(v).norm();
        if n.dot(self.cam - center) < 0.0 {
            n = -n;
        }
        let per_metre = 1.0 / tex.look().metres;
        let b = &mut self.batches[self.layer * SLOTS + tex as usize];
        let base = b.v.len() as u32;
        for (su, sv) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
            let p = center + u * su + v * sv;
            b.v.push(Self::vert(p, box_uv(p, n, per_metre), n, kind, color));
        }
        b.i.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn blob(&mut self, center: Vec3, radii: Vec3, rot: &Mat3, color: Color, tex: Tex, kind: f32) {
        let big = radii.x.max(radii.y).max(radii.z);
        if !self.in_sight(center, big) {
            return;
        }
        // Small or far away: fewer triangles.
        let seen = big / ((center - self.cam).len() + 0.1);
        let (rings, segs) = if seen > 0.05 { (12u32, 18u32) } else if seen > 0.012 { (8, 12) } else { (4, 7) };
        let b = &mut self.batches[self.layer * SLOTS + tex as usize];
        let base = b.v.len() as u32;
        for r in 0..=rings {
            let theta = std::f32::consts::PI * r as f32 / rings as f32;
            for s in 0..=segs {
                let phi = std::f32::consts::TAU * s as f32 / segs as f32;
                let u = Vec3::new(theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin());
                let p = center + rot.mul_vec(Vec3::new(u.x * radii.x, u.y * radii.y, u.z * radii.z));
                let n = rot.mul_vec(Vec3::new(u.x / radii.x, u.y / radii.y, u.z / radii.z)).norm();
                b.v.push(Self::vert(p, [phi * big, theta * big], n, kind, color));
            }
        }
        for r in 0..rings {
            for s in 0..segs {
                let a = base + r * (segs + 1) + s;
                let d = a + segs + 1;
                b.i.extend([a, d, a + 1, a + 1, d, d + 1]);
            }
        }
    }

    pub fn tube(&mut self, ends: [Vec3; 2], radii: [f32; 2], color: Color, tex: Tex, kind: f32) {
        const SEGS: u32 = 18;
        let along = ends[1] - ends[0];
        let len = along.len();
        if len < 1e-6 || !self.in_sight((ends[0] + ends[1]) * 0.5, len * 0.5 + radii[0].max(radii[1])) {
            return;
        }
        let x = along * (1.0 / len);
        let y = x.cross(if x.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) }).norm();
        let z = x.cross(y);
        let lean = (radii[0] - radii[1]) / len;
        let around = |k: u32| {
            let a = std::f32::consts::TAU * k as f32 / SEGS as f32;
            y * a.cos() + z * a.sin()
        };
        let b = &mut self.batches[self.layer * SLOTS + tex as usize];
        let base = b.v.len() as u32;
        for k in 0..=SEGS {
            let out = around(k);
            let n = (out + x * lean).norm();
            for e in 0..2 {
                b.v.push(Self::vert(ends[e] + out * radii[e], [k as f32 / SEGS as f32, e as f32 * len], n, kind, color));
            }
            if k < SEGS {
                let q = base + k * 2;
                b.i.extend([q, q + 1, q + 2, q + 2, q + 1, q + 3]);
            }
        }
        // Flat ends.
        for (e, n) in [(0, -x), (1, x)] {
            let mid = b.v.len() as u32;
            b.v.push(Self::vert(ends[e], [0.0; 2], n, kind, color));
            b.v.extend((0..=SEGS).map(|k| Self::vert(ends[e] + around(k) * radii[e], [0.0; 2], n, kind, color)));
            b.i.extend((1..=SEGS).flat_map(|k| [mid, mid + k, mid + k + 1]));
        }
    }

    pub fn fan(&mut self, centre: Vec3, rim: &[Vec3], inner: Color, outer: Color) {
        let b = &mut self.batches[self.layer * SLOTS + SOFT];
        let base = b.v.len() as u32;
        let up = Vec3::new(0.0, 1.0, 0.0);
        b.v.push(Self::vert(centre, [0.0; 2], up, KIND_LIT, inner));
        b.v.extend(rim.iter().map(|r| Self::vert(*r, [0.0; 2], up, KIND_LIT, outer)));
        for k in 1..rim.len() as u32 {
            b.i.extend([base, base + k, base + k + 1]);
        }
    }

    /// A beam that always faces you, clear at its sides and fading out as it rises. It
    /// never gets thinner than a few pixels, so it can't break up into a flickering line.
    pub fn beacon(&mut self, foot: Vec3, tall: f32, color: Color, strength: f32) {
        let to = foot - self.cam;
        let far = (to.x * to.x + to.z * to.z).sqrt().max(0.1);
        let half = (far * 0.008).max(0.45);
        let side = Vec3::new(-to.z / far, 0.0, to.x / far) * half;
        let up = Vec3::new(0.0, 1.0, 0.0);
        let b = &mut self.batches[self.layer * SLOTS + SOFT];
        let base = b.v.len() as u32;
        for (h, a) in [(0.0, 1.0), (0.35, 0.65), (1.0, 0.0)] {
            for (s, k) in [(-1.0, 0.0), (0.0, a), (1.0, 0.0)] {
                b.v.push(Self::vert(foot + up * (tall * h) + side * s, [0.0; 2], up, KIND_LIT, Color::rgba(color.r, color.g, color.b, k * strength)));
            }
        }
        for q in [0, 1, 3, 4] {
            let q = base + q;
            b.i.extend([q, q + 1, q + 4, q, q + 4, q + 3]);
        }
    }

    fn uniforms<const N: usize>(&self, view: Mat4, size: (u32, u32), tex: Option<Tex>) -> WorldUniforms<N> {
        let mut u = WorldUniforms {
            mvp: view,
            cam: [self.cam.x, self.cam.y, self.cam.z, 0.0],
            fog: [FOG.r, FOG.g, FOG.b, self.indoors as u8 as f32],
            screen: [1.0 / size.0 as f32, 1.0 / size.1 as f32, 0.0, 0.0],
            surface: [0.0; 4],
            lights: [[0.0, -9999.0, 0.0, 1.0]; N],
            tints: [[0.0; 4]; N],
        };
        if let Some(t) = tex {
            let l = t.look();
            u.surface = [l.gloss, l.mirror, l.bump, l.puddles];
        }
        // `end` sorted them, nearest first. Those about to drop out of the list
        // fade first, so lights never pop.
        let last = self.lights.get(N).map_or(f32::MAX, |l| (l.0 - self.cam).len() - l.1);
        for (k, (at, reach, c)) in self.lights.iter().take(N).enumerate() {
            let fade = ((last - ((*at - self.cam).len() - reach)) / 12.0).clamp(0.0, 1.0);
            u.lights[k] = [at.x, at.y, at.z, *reach];
            u.tints[k] = [c.r * fade, c.g * fade, c.b * fade, 0.0];
        }
        u
    }

    /// Draw one layer: the solid things material by material, then the see-through ones.
    fn layer<const N: usize>(&self, ctx: &mut dyn RenderingBackend, pipe: &Pipeline, ranges: &[Range], layer: usize, view: Mat4, size: (u32, u32), mirror: TextureId) {
        ctx.apply_pipeline(pipe);
        let mut u: WorldUniforms<N> = self.uniforms(view, size, None);
        for (k, tex) in Tex::ALL.iter().enumerate() {
            let r = ranges[layer * SLOTS + k];
            if r.len > 0 {
                let l = tex.look();
                u.surface = [l.gloss, l.mirror, l.bump, l.puddles];
                ctx.apply_bindings_from_slice(&[self.vbuf.0], self.ibuf.0, &[self.textures[k], mirror]);
                ctx.apply_uniforms(UniformsSource::table(&u));
                ctx.draw(r.start as i32, r.len as i32, 1);
            }
        }
        let r = ranges[layer * SLOTS + SOFT];
        if r.len > 0 {
            ctx.apply_pipeline(&self.soft);
            ctx.apply_bindings_from_slice(&[self.vbuf.0], self.ibuf.0, &[]);
            ctx.apply_uniforms(UniformsSource::table(&view));
            ctx.draw(r.start as i32, r.len as i32, 1);
        }
    }

    /// Draw everything collected since `begin`.
    pub fn end(&mut self, ctx: &mut dyn RenderingBackend, size: (u32, u32), sky: Color) {
        let cam = self.cam;
        let far = |l: &(Vec3, f32, Color)| (l.0 - cam).len() - l.1;
        self.lights.sort_by(|a, b| far(a).total_cmp(&far(b)));

        // Everything into one vertex and one index buffer.
        let (verts, idx) = self.batches.iter().fold((0, 0), |a, b| (a.0 + b.v.len(), a.1 + b.i.len()));
        if verts == 0 {
            return;
        }
        let mut all_v = Vec::with_capacity(verts);
        let mut all_i = Vec::with_capacity(idx);
        let ranges: Vec<Range> = self
            .batches
            .iter()
            .map(|b| {
                let (base, start) = (all_v.len() as u32, all_i.len());
                all_v.extend_from_slice(&b.v);
                all_i.extend(b.i.iter().map(|i| i + base));
                Range { start, len: b.i.len() }
            })
            .collect();
        fit::<Vert>(ctx, &mut self.vbuf, BufferType::VertexBuffer, verts);
        fit::<u32>(ctx, &mut self.ibuf, BufferType::IndexBuffer, idx);
        ctx.buffer_update(self.vbuf.0, BufferSource::slice(&all_v));
        ctx.buffer_update(self.ibuf.0, BufferSource::slice(&all_i));

        let clear = PassAction::Clear { color: Some((sky.r, sky.g, sky.b, 0.0)), depth: Some(1.0), stencil: None };
        let high = self.high.as_ref().filter(|_| !self.want_low);
        let Some(high) = high else {
            ctx.begin_default_pass(clear);
            self.layer::<LIGHTS_LOW>(ctx, &self.low, &ranges, 0, self.view[0], size, self.textures[0]);
            ctx.clear(None, Some(1.0), None);
            self.layer::<LIGHTS_LOW>(ctx, &self.low, &ranges, 1, self.view[1], size, self.textures[0]);
            ctx.end_render_pass();
            return;
        };
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            if let Some(old) = self.targets.take() {
                old.delete(ctx);
            }
            self.targets = Some(Targets::new(ctx, size));
        }
        let t = self.targets.as_ref().expect("just made");

        // 1. The world below the road.
        ctx.begin_pass(Some(t.mirror), clear);
        let flip = self.view[0] * Mat4::from_scale(vec3(1.0, -1.0, 1.0));
        let half = ((size.0 / 2).max(1), (size.1 / 2).max(1));
        self.layer::<LIGHTS_LOW>(ctx, &high.mirror, &ranges, 0, flip, half, self.textures[0]);
        ctx.end_render_pass();

        // 2. The world, then your hands on top.
        ctx.begin_pass(Some(t.scene), PassAction::Clear { color: Some((sky.r, sky.g, sky.b, 0.0)), depth: Some(1.0), stencil: None });
        self.layer::<LIGHTS_HIGH>(ctx, &high.world, &ranges, 0, self.view[0], size, t.mirror_tex);
        ctx.clear(None, Some(1.0), None);
        self.layer::<LIGHTS_HIGH>(ctx, &high.world, &ranges, 1, self.view[1], size, t.mirror_tex);
        ctx.end_render_pass();

        // 3. Glow: tight, then wide.
        let mut from = t.scene_tex;
        for (k, (pass, tex, sz)) in t.blur.iter().enumerate() {
            let (sx, sy) = (1.0 / sz.0 as f32, 1.0 / sz.1 as f32);
            let dir: [f32; 4] = if k % 2 == 0 { [sx, 0.0, (k == 0) as u8 as f32, 0.0] } else { [0.0, sy, 0.0, 0.0] };
            ctx.begin_pass(Some(*pass), PassAction::Nothing);
            ctx.apply_pipeline(&high.blur);
            ctx.apply_bindings_from_slice(&[self.quad.0], self.quad.1, &[from]);
            ctx.apply_uniforms(UniformsSource::table(&dir));
            ctx.draw(0, 6, 1);
            ctx.end_render_pass();
            from = *tex;
        }

        // 4. Add it up on screen.
        ctx.begin_default_pass(PassAction::Nothing);
        ctx.apply_pipeline(&high.finish);
        ctx.apply_bindings_from_slice(&[self.quad.0], self.quad.1, &[t.scene_tex, t.blur[1].1, t.blur[3].1]);
        ctx.draw(0, 6, 1);
        ctx.end_render_pass();
    }
}

/// Where in the texture a point on a flat face falls. Based on the position in
/// the world, so neighbouring boxes join up without a seam.
fn box_uv(p: Vec3, n: Vec3, per_metre: f32) -> [f32; 2] {
    if n.y.abs() > 0.9 {
        [p.x * per_metre, p.z * per_metre]
    } else {
        let k = per_metre / (n.x * n.x + n.z * n.z).sqrt().max(1e-3);
        [(p.x * n.z - p.z * n.x) * k, p.y * per_metre]
    }
}
