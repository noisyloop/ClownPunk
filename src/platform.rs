//! The ONLY file that talks to macroquad (with its renderer, `platform/gfx.rs`).
//!
//! Everything the game needs from the outside world goes through here:
//!   * window creation + the frame loop      (`run`, `next_frame`, `frame_time`)
//!   * input, already translated to game actions (`Input`, `poll_input`)
//!   * the 3D camera and box/sphere drawing   (`set_camera`, `draw_box`, ...)
//!   * 2D HUD drawing and text                (`draw_rect`, `draw_text`, ...)
//!   * random numbers                         (`rand_range`)
//!   * looping background music               (`start_music`, `toggle_music`)
//!
//! To port the game to your own winit + wgpu engine, re-implement exactly the
//! public functions in this file. No other module needs to change.
mod gfx;
mod textures;
use crate::math::{Color, Mat3, Vec2, Vec3};
use macroquad as mq;
use gfx::Gfx;
pub use textures::Tex;
use std::cell::RefCell;

// ---------------------------------------------------------------- window ---

/// Opens the window and runs `app` (an async fn that loops on `next_frame`).
pub fn run<F: std::future::Future<Output = ()> + 'static>(app: F) {
    let conf = mq::window::Conf {
        window_title: "ClownPunk".to_owned(),
        window_width: 1280,
        window_height: 720,
        sample_count: 4,
        icon: Some(window_icon()),
        platform: mq::miniquad::conf::Platform {
            linux_wm_class: crate::desktop::APP_ID, // how desktops find our icon
            ..Default::default()
        },
        ..Default::default()
    };
    mq::Window::from_config(conf, app);
}

fn window_icon() -> mq::miniquad::conf::Icon {
    fn to_array<const N: usize>(size: usize) -> [u8; N] {
        crate::icon::render(size).try_into().expect("icon size")
    }
    mq::miniquad::conf::Icon {
        small: to_array::<{ 16 * 16 * 4 }>(16),
        medium: to_array::<{ 32 * 32 * 4 }>(32),
        big: to_array::<{ 64 * 64 * 4 }>(64),
    }
}

/// F3: show how many pictures a second you get.
pub fn rate_key() -> bool {
    mq::input::is_key_pressed(mq::input::KeyCode::F3)
}

/// Finish the frame (presents, polls OS events). Call once per loop iteration.
pub async fn next_frame() {
    mq::window::next_frame().await;
}

/// Seconds the last frame took, clamped so a hitch can't explode the simulation.
pub fn frame_time() -> f32 {
    mq::time::get_frame_time().min(0.1)
}

pub fn screen_size() -> Vec2 {
    Vec2::new(mq::window::screen_width(), mq::window::screen_height())
}

// ----------------------------------------------------------------- input ---

/// One frame of player intent, expressed as game actions rather than keys.
/// Fields marked (edge) are true only on the frame the key went down.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,     // (edge) Space
    pub interact: bool, // (edge) E
    pub exit_car: bool, // (edge) F
    pub shoot: bool,    // (edge) left mouse
    pub fire_held: bool, // held: left mouse (the UFO weapons auto-fire)
    pub turbo: bool,    // held: Shift
    pub up: bool,       // held: Space (UFO climbs)
    pub down: bool,     // held: C / Ctrl (UFO descends)
    pub laser: bool,    // (edge) right mouse / G: clown laser burst
    pub confirm: bool,  // (edge) Enter / Space / click, for menus
    pub pause: bool,    // (edge) Esc
    pub restart: bool,  // (edge) R
    pub quit: bool,     // (edge) Q, only acted upon in menus
    pub music: bool,    // (edge) M, toggles the music
    pub drone: bool,    // (edge) Q while playing: launch / recall the drone
    pub graphics: bool, // (edge) V, switches between high and low graphics
    pub shop: bool,     // (edge) B, opens the upgrade shop from menus
    pub weapon: u8,     // (edge) 1-9: UFO weapon, gadget, shop item or difficulty (0 = none)
    pub page: i8,       // (edge) Tab / arrows: +1 next / -1 previous shop page
    pub weapon_step: i8, // (edge) mouse wheel: +1 next / -1 previous weapon
    /// Mouse movement this frame in pixels (+x right, +y down); 0 unless captured.
    pub look_dx: f32,
    pub look_dy: f32,
}

impl Input {
    /// The fixed-step loop may run several ticks per rendered frame. One-shot
    /// events (edges and mouse movement) must only be seen by the first tick,
    /// so the loop calls this after each tick.
    pub fn consume_events(&mut self) {
        self.jump = false;
        self.interact = false;
        self.exit_car = false;
        self.shoot = false;
        self.laser = false;
        self.confirm = false;
        self.pause = false;
        self.restart = false;
        self.quit = false;
        self.music = false;
        self.drone = false;
        self.graphics = false;
        self.shop = false;
        self.weapon = 0;
        self.page = 0;
        self.weapon_step = 0;
        self.look_dx = 0.0;
        self.look_dy = 0.0;
    }
}

thread_local! {
    static CAPTURED: RefCell<bool> = const { RefCell::new(false) };
    static SKIP_LOOK: RefCell<u8> = const { RefCell::new(0) };
}

/// Lock + hide the cursor (gameplay) or release it (menus / pause).
pub fn set_mouse_captured(captured: bool) {
    CAPTURED.with(|c| {
        if *c.borrow() != captured {
            *c.borrow_mut() = captured;
            mq::input::set_cursor_grab(captured);
            mq::input::show_mouse(!captured);
            // The first delta after a mode switch is garbage; skip it.
            SKIP_LOOK.with(|s| *s.borrow_mut() = 2);
        }
    });
}

pub fn poll_input() -> Input {
    use mq::input::*;
    let captured = CAPTURED.with(|c| *c.borrow());
    let (mut dx, mut dy) = (0.0, 0.0);
    if captured {
        // macroquad reports (last - current) in -1..1 screen space; convert to pixels.
        let d = mouse_delta_position();
        let s = screen_size();
        dx = -d.x * s.x * 0.5;
        dy = -d.y * s.y * 0.5;
        let skip = SKIP_LOOK.with(|s| {
            let mut s = s.borrow_mut();
            let v = *s;
            *s = s.saturating_sub(1);
            v > 0
        });
        if skip {
            dx = 0.0;
            dy = 0.0;
        }
        dx = dx.clamp(-300.0, 300.0);
        dy = dy.clamp(-300.0, 300.0);
    }
    let click = is_mouse_button_pressed(MouseButton::Left);
    Input {
        forward: is_key_down(KeyCode::W) || is_key_down(KeyCode::Up),
        back: is_key_down(KeyCode::S) || is_key_down(KeyCode::Down),
        left: is_key_down(KeyCode::A) || is_key_down(KeyCode::Left),
        right: is_key_down(KeyCode::D) || is_key_down(KeyCode::Right),
        jump: is_key_pressed(KeyCode::Space),
        interact: is_key_pressed(KeyCode::E),
        exit_car: is_key_pressed(KeyCode::F),
        shoot: click && captured,
        fire_held: captured && is_mouse_button_down(MouseButton::Left),
        turbo: is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
        up: is_key_down(KeyCode::Space),
        down: is_key_down(KeyCode::C) || is_key_down(KeyCode::LeftControl),
        laser: captured && (is_mouse_button_pressed(MouseButton::Right) || is_key_pressed(KeyCode::G)),
        confirm: is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) || click,
        pause: is_key_pressed(KeyCode::Escape),
        restart: is_key_pressed(KeyCode::R),
        quit: is_key_pressed(KeyCode::Q),
        music: is_key_pressed(KeyCode::M),
        drone: is_key_pressed(KeyCode::Q),
        graphics: is_key_pressed(KeyCode::V),
        shop: is_key_pressed(KeyCode::B),
        weapon: [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9]
            .iter()
            .position(|k| is_key_pressed(*k))
            .map_or(0, |i| i as u8 + 1),
        page: (is_key_pressed(KeyCode::Tab) || is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D)) as i8 - (is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A)) as i8,
        weapon_step: {
            let w = mouse_wheel().1;
            if w > 0.0 { 1 } else if w < 0.0 { -1 } else { 0 }
        },
        look_dx: dx,
        look_dy: dy,
    }
}

// ----------------------------------------------------------------- music ---

const MUSIC_VOLUME: f32 = 0.45;

thread_local! {
    /// The looping soundtrack and whether it is currently audible.
    static MUSIC: RefCell<Option<(mq::audio::Sound, bool)>> = const { RefCell::new(None) };
}

/// Start looping a WAV soundtrack. Music is optional: if the sound system
/// can't decode it or there is no audio device, the game just stays quiet.
pub async fn start_music(wav: &[u8]) {
    if env("CLOWNPUNK_NO_MUSIC").is_some() {
        return;
    }
    if let Ok(sound) = mq::audio::load_sound_from_bytes(wav).await {
        mq::audio::play_sound(&sound, mq::audio::PlaySoundParams { looped: true, volume: MUSIC_VOLUME });
        MUSIC.with(|m| *m.borrow_mut() = Some((sound, true)));
    }
}

thread_local! {
    static SFX: RefCell<Vec<Option<mq::audio::Sound>>> = const { RefCell::new(Vec::new()) };
    static SFX_ON: RefCell<bool> = const { RefCell::new(true) };
}

/// Load every sound effect (index = `Sfx as usize`). Quiet if there is no audio device.
pub async fn load_sfx(wavs: &[Vec<u8>]) {
    if env("CLOWNPUNK_NO_MUSIC").is_some() {
        return;
    }
    let mut v = Vec::new();
    for w in wavs {
        v.push(mq::audio::load_sound_from_bytes(w).await.ok());
    }
    SFX.with(|s| *s.borrow_mut() = v);
}

pub fn play_sfx(index: usize, volume: f32) {
    if !SFX_ON.with(|o| *o.borrow()) {
        return;
    }
    SFX.with(|s| {
        if let Some(Some(sound)) = s.borrow().get(index) {
            mq::audio::play_sound(sound, mq::audio::PlaySoundParams { looped: false, volume: volume.clamp(0.0, 1.0) });
        }
    });
}

/// Mute / unmute the soundtrack and the effects (M key).
pub fn toggle_music() {
    SFX_ON.with(|o| {
        let v = *o.borrow();
        *o.borrow_mut() = !v;
    });
    MUSIC.with(|m| {
        if let Some((sound, on)) = m.borrow_mut().as_mut() {
            *on = !*on;
            mq::audio::set_sound_volume(sound, if *on { MUSIC_VOLUME } else { 0.0 });
        }
    });
}

// ---------------------------------------------------------------- random ---

pub use crate::rng::{rand_chance, rand_range};

// ---------------------------------------------------------------- camera ---

thread_local! {
    static GFX: RefCell<Option<Gfx>> = const { RefCell::new(None) };
    static SKY: RefCell<Color> = const { RefCell::new(Color::rgb(0.0, 0.0, 0.0)) };
    /// The camera's matrix, for `world_to_screen`.
    static VIEW: RefCell<mq::math::Mat4> = const { RefCell::new(mq::math::Mat4::IDENTITY) };
}

fn with_gfx(f: impl FnOnce(&mut Gfx)) {
    GFX.with(|g| {
        // SAFETY: only ever called from inside macroquad's main loop, on its thread.
        let gfx = &mut *g.borrow_mut();
        f(gfx.get_or_insert_with(|| Gfx::new(unsafe { mq::window::get_internal_gl() }.quad_context)));
    });
}

fn to_mq(c: Color) -> mq::color::Color {
    mq::color::Color::new(c.r, c.g, c.b, c.a)
}
fn to_mq3(v: Vec3) -> mq::math::Vec3 {
    mq::math::vec3(v.x, v.y, v.z)
}

/// First-person camera. Builds a look-at camera from yaw/pitch:
///   forward = (cos(pitch)cos(yaw), sin(pitch), cos(pitch)sin(yaw))
/// `roll` tilts the horizon (used for carving lean). `indoors` changes the lighting,
/// `low` picks the light graphics for slow computers.
pub fn begin_3d(sky: Color, pos: Vec3, yaw: f32, pitch: f32, roll: f32, fov_deg: f32, indoors: bool, low: bool) {
    let fwd = Vec3::new(pitch.cos() * yaw.cos(), pitch.sin(), pitch.cos() * yaw.sin());
    let right = fwd.cross(Vec3::new(0.0, 1.0, 0.0)).norm();
    let up = Vec3::new(0.0, 1.0, 0.0) * roll.cos() + right * roll.sin();
    let look = mq::math::Mat4::look_at_rh(to_mq3(pos), to_mq3(pos + fwd), to_mq3(up));
    let s = screen_size();
    let lens = |near: f32, far: f32| mq::math::Mat4::perspective_rh_gl(fov_deg.to_radians(), s.x / s.y.max(1.0), near, far) * look;
    // A nearest distance that isn't too small keeps far-off road paint from
    // shimmering; your hands are closer than that and get their own.
    let view = [lens(0.15, 700.0), lens(0.04, 20.0)];
    VIEW.with(|v| *v.borrow_mut() = view[0]);
    SKY.with(|k| *k.borrow_mut() = sky);
    with_gfx(|g| {
        g.want_low = low;
        g.begin(pos, view, indoors);
    });
}

/// Everything drawn after this is held in your hands: always in front, never mirrored.
pub fn begin_hands() {
    with_gfx(Gfx::hands);
}

/// A lamp or a neon sign lighting up what's around it.
pub fn add_light(at: Vec3, reach: f32, color: Color) {
    with_gfx(|g| g.add_light(at, reach, color));
}

/// Finish the 3D picture and switch to 2D screen-space drawing (HUD). Origin
/// top-left, y down, pixels.
pub fn begin_ui() {
    let (w, h) = mq::miniquad::window::screen_size();
    let sky = SKY.with(|k| *k.borrow());
    // SAFETY: as in `with_gfx`; nothing else holds the context here.
    with_gfx(|g| g.end(unsafe { mq::window::get_internal_gl() }.quad_context, (w.max(1.0) as u32, h.max(1.0) as u32), sky));
    mq::camera::set_default_camera();
}

/// Project a world point to screen pixels (None if behind the camera).
/// This is just `matrix * point` followed by the perspective divide.
pub fn world_to_screen(p: Vec3) -> Option<Vec2> {
    let m = VIEW.with(|v| *v.borrow());
    let clip = m * mq::math::vec4(p.x, p.y, p.z, 1.0);
    if clip.w <= 0.01 {
        return None;
    }
    let ndc = clip / clip.w;
    if ndc.z > 1.0 || ndc.x.abs() > 1.5 || ndc.y.abs() > 1.5 {
        return None;
    }
    let s = screen_size();
    Some(Vec2::new((ndc.x * 0.5 + 0.5) * s.x, (1.0 - (ndc.y * 0.5 + 0.5)) * s.y))
}

// --------------------------------------------------------------- drawing ---

/// How a surface takes light.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mat {
    /// Lit, smooth and plain.
    Lit,
    /// Lit, with a texture and that material's shine.
    Of(Tex),
    /// Neon: its own light, with a glow around it.
    Glow,
    /// Skybox dots: no shading, no fog.
    Sky,
}

impl Mat {
    fn parts(self) -> (Tex, f32) {
        match self {
            Mat::Lit => (Tex::Plain, 0.0),
            Mat::Of(t) => (t, 0.0),
            Mat::Glow => (Tex::Plain, gfx::KIND_GLOW),
            Mat::Sky => (Tex::Plain, gfx::KIND_SKY),
        }
    }
}

/// Draw an oriented box: `center` in world space, full `size` (x,y,z) in model
/// space, `rot` maps model axes to world axes.
pub fn draw_box(center: Vec3, size: Vec3, rot: &Mat3, color: Color, mat: Mat) {
    let (tex, kind) = mat.parts();
    with_gfx(|g| g.boxy(center, size, rot, color, tex, kind));
}

/// A flat rectangle around `center` with half-sizes `u` and `v`.
pub fn draw_panel(center: Vec3, u: Vec3, v: Vec3, color: Color, mat: Mat) {
    let (tex, kind) = mat.parts();
    with_gfx(|g| g.panel(center, u, v, color, tex, kind));
}

/// A smooth ellipsoid: `radii` are the half-sizes along the model axes, `rot`
/// orients them. A cheap way to get round heads, limbs, wheels and leaves.
pub fn draw_blob(center: Vec3, radii: Vec3, rot: &Mat3, color: Color, mat: Mat) {
    let (tex, kind) = mat.parts();
    with_gfx(|g| g.blob(center, radii, rot, color, tex, kind));
}

/// A round tube from `a` to `b`, `ra` thick at one end and `rb` at the other.
pub fn draw_tube(a: Vec3, b: Vec3, ra: f32, rb: f32, color: Color, mat: Mat) {
    let (tex, kind) = mat.parts();
    with_gfx(|g| g.tube([a, b], [ra, rb], color, tex, kind));
}

/// Axis-aligned convenience wrapper.
pub fn draw_aabb(center: Vec3, size: Vec3, color: Color, mat: Mat) {
    draw_box(center, size, &Mat3::IDENTITY, color, mat);
}

/// A see-through fan of triangles from `centre` to the points of `rim`.
pub fn draw_fan(centre: Vec3, rim: &[Vec3], inner: Color, outer: Color) {
    with_gfx(|g| g.fan(centre, rim, inner, outer));
}

/// A soft beam of light standing on `foot`, so you can find things from afar.
/// `strength` runs from 0 to 1.
pub fn draw_beacon(foot: Vec3, tall: f32, color: Color, strength: f32) {
    with_gfx(|g| g.beacon(foot, tall, color, strength));
}

/// A see-through disc spanned by the half-axes `a` and `b`.
pub fn draw_disc(centre: Vec3, a: Vec3, b: Vec3, inner: Color, outer: Color) {
    const N: usize = 24;
    let rim: [Vec3; N + 1] = std::array::from_fn(|k| {
        let t = k as f32 * std::f32::consts::TAU / N as f32;
        centre + a * t.cos() + b * t.sin()
    });
    draw_fan(centre, &rim, inner, outer);
}

/// A soft shadow under something standing at `at`: `long` ahead, `wide` across.
pub fn draw_shadow(at: Vec3, yaw: f32, long: f32, wide: f32) {
    let f = Vec3::new(yaw.cos(), 0.0, yaw.sin());
    let r = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
    draw_disc(at + Vec3::new(0.0, 0.055, 0.0), f * long, r * wide, Color::rgba(0.0, 0.0, 0.02, 0.6), Color::rgba(0.0, 0.0, 0.02, 0.0));
}

/// Flat-coloured sphere (moon, pistol-ball effects).
pub fn draw_ball(center: Vec3, radius: f32, color: Color) {
    with_gfx(|g| g.blob(center, Vec3::new(radius, radius, radius), &Mat3::IDENTITY, color, Tex::Plain, gfx::KIND_FLAT));
}

// ------------------------------------------------------------------ 2D UI ---

pub fn draw_rect(x: f32, y: f32, w: f32, h: f32, color: Color) {
    mq::shapes::draw_rectangle(x, y, w, h, to_mq(color));
}
pub fn draw_circle(x: f32, y: f32, r: f32, color: Color) {
    mq::shapes::draw_circle(x, y, r, to_mq(color));
}
pub fn draw_ring(x: f32, y: f32, r: f32, thick: f32, color: Color) {
    mq::shapes::draw_circle_lines(x, y, r, thick, to_mq(color));
}
/// A filled five-pointed star.
pub fn draw_star(x: f32, y: f32, r: f32, color: Color) {
    let point = |i: usize| {
        let a = i as f32 * std::f32::consts::TAU / 10.0 - std::f32::consts::FRAC_PI_2;
        let k = if i.is_multiple_of(2) { r } else { r * 0.45 };
        mq::math::vec2(x + a.cos() * k, y + a.sin() * k)
    };
    for i in 0..10 {
        mq::shapes::draw_triangle(mq::math::vec2(x, y), point(i), point(i + 1), to_mq(color));
    }
}
/// Text with its baseline at `y`.
pub fn draw_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    mq::text::draw_text(text, x, y, size, to_mq(color));
}
pub fn text_width(text: &str, size: f32) -> f32 {
    mq::text::measure_text(text, None, size as u16, 1.0).width
}

// ------------------------------------------------------------- debugging ---

/// Save the current frame to a PNG (used by the automated smoke test).
pub fn save_screenshot(path: &str) {
    mq::texture::get_screen_data().export_png(path);
}

/// Read an environment variable (test hooks only).
pub fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}
