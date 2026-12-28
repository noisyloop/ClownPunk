//! ClownPunk - the program and its fixed-timestep loop.
//!
//! The simulation always advances in exact 1/60 s steps (`TICK`), no matter how
//! fast frames are rendered: each frame we add the elapsed real time to an
//! accumulator and run as many fixed ticks as fit. This keeps physics and AI
//! deterministic and independent of frame rate.
mod activity;
mod allies;
mod car;
mod collision;
mod config;
mod cops;
#[allow(clippy::disallowed_methods)] // never part of a replay
mod desktop;
mod drone;
mod heist;
#[allow(clippy::disallowed_methods)] // never part of a replay
mod icon;
mod interior;
mod math;
#[allow(clippy::disallowed_methods)] // never part of a replay
mod music;
#[allow(clippy::disallowed_methods)] // never part of a replay
mod platform;
mod people;
mod player;
mod proof;
mod pursuit;
#[allow(clippy::disallowed_methods)] // never part of a replay
mod render;
pub mod replay;
mod rng;
mod save;
#[allow(clippy::disallowed_methods)] // never part of a replay
mod sfx;
mod sights;
#[allow(clippy::disallowed_methods)] // never part of a replay
mod smoke;
mod state;
mod street;
mod ufo;
mod world;
mod zombies;

use state::{smooth::Smooth, Game};

const TICK: f32 = 1.0 / 60.0;

async fn app() {
    platform::start_music(&music::wav_bytes()).await;
    platform::load_sfx(&sfx::Sfx::ALL.map(sfx::wav_bytes)).await;
    // Optional headless smoke test (see smoke.rs); None in normal play. It plays with an
    // empty save and never writes one, or its staged runs would count as yours.
    let mut smoke = smoke::Smoke::from_env();
    let save = if smoke.is_none() { save::load() } else { save::Save::default() };
    let mut game = Game::new(rng::fresh_seed(), save);
    game.hand_out_presents();
    let mut proof = save::replay_path().filter(|_| smoke.is_none()).map(proof::Proof::new);
    let mut accumulator = 0.0f32;
    let mut input = platform::Input::default();

    let mut smooth = Smooth::default();
    let (mut show_rate, mut rate) = (false, 60.0f32);

    loop {
        // Mouse lock follows the game mode (locked while playing).
        platform::set_mouse_captured(game.wants_mouse_capture());

        // Merge this frame's input with any leftover one-shot events.
        let fresh = platform::poll_input();
        if fresh.music {
            platform::toggle_music();
        }
        input.forward = fresh.forward;
        input.back = fresh.back;
        input.left = fresh.left;
        input.right = fresh.right;
        input.jump |= fresh.jump;
        input.interact |= fresh.interact;
        input.exit_car |= fresh.exit_car;
        input.shoot |= fresh.shoot;
        input.fire_held = fresh.fire_held;
        input.turbo = fresh.turbo;
        input.up = fresh.up;
        input.down = fresh.down;
        input.laser |= fresh.laser;
        input.confirm |= fresh.confirm;
        input.pause |= fresh.pause;
        input.restart |= fresh.restart;
        input.quit |= fresh.quit;
        input.drone |= fresh.drone;
        input.graphics |= fresh.graphics;
        input.shop |= fresh.shop;
        input.weapon = if fresh.weapon != 0 { fresh.weapon } else { input.weapon };
        input.page = if fresh.page != 0 { fresh.page } else { input.page };
        input.weapon_step += fresh.weapon_step;
        input.look_dx += fresh.look_dx;
        input.look_dy += fresh.look_dy;

        // The smoke test scripts input on top of the real thing.
        if let Some(sm) = &mut smoke {
            if sm.step(&mut input, &mut game) {
                break;
            }
        }

        let took = platform::frame_time();
        accumulator += took;
        rate += (1.0 / took.max(0.001) - rate) * 0.05;
        show_rate ^= platform::rate_key();
        while accumulator >= TICK {
            if accumulator < TICK * 2.0 {
                smooth.remember(&mut game); // the last tick before this picture
            }
            game.update(&input, TICK);
            input.consume_events(); // one-shot events are seen by exactly one tick
            accumulator -= TICK;
        }

        if std::mem::take(&mut game.save_dirty) && smoke.is_none() {
            save::store(&game.save);
        }
        let finished = game.finished.take();
        if let Some(p) = &mut proof {
            finished.into_iter().for_each(|r| p.offer(r));
            game.verified = p.poll();
        }
        for (s, v) in game.sfx.drain(..) {
            platform::play_sfx(s as usize, v);
        }
        if game.quit {
            proof.iter_mut().for_each(proof::Proof::close);
            break;
        }
        // The smoke test only needs the full graphics for frames it photographs.
        let quick = smoke.as_ref().is_some_and(|sm| !sm.wants_picture());
        smooth.blend(&mut game, accumulator / TICK);
        render::draw(&game, quick);
        smooth.restore(&mut game);
        if show_rate {
            render::draw_rate(rate);
        }
        if let Some(sm) = &mut smoke {
            sm.capture(); // screenshots must be taken before the buffer swap
        }
        platform::next_frame().await;
    }
}

/// The whole program. Returns its exit code.
pub fn start() -> i32 {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|a| a == "--verify") {
        // No window, no sound, no save file: just the answer.
        return replay::verify_command(args.next().as_deref());
    }
    desktop::register();
    platform::run(app());
    0
}
