<p align="center">
  <img src="docs/clown.png" alt="The clown" width="160">
</p>

<h1 align="center">ClownPunk</h1>

**ClownPunk** is a small offline first-person 3D game written in Rust, with a punk
soundtrack. You are a clown on a skateboard. Green zombies shamble after you through a parking lot. Shoot them
with a wobbly toy pistol (or run them over), jump in any car, then drive the neon
Las-Vegas-style Strip to the finish arch. The road winds left and right, jump
ramps launch your car into the air (with a guaranteed clear landing), Shift
gives you turbo, a crew of clown friends fights alongside you, and when the
zombies close in you can unleash your clown-laser super power. A run takes
about 5 minutes.

Everything is drawn with coloured boxes and rounded blobs, and the music is
synthesised at startup: no asset files, no textures, no samples. The only
dependency is [macroquad](https://crates.io/crates/macroquad) (window, input,
GL drawing, audio, random numbers).

## Screenshots

<p align="center">
  <img src="docs/title.png" alt="The ClownPunk title screen" width="720"><br>
  <sub>The title screen, over the parking lot.</sub>
</p>
<p align="center">
  <img src="docs/skate.png" alt="Skating down the neon Strip and shooting a zombie" width="720"><br>
  <sub>Skating the neon Strip, shooting zombies with the wobbly pistol.</sub>
</p>
<p align="center">
  <img src="docs/drive.png" alt="Driving a car through a zombie" width="720"><br>
  <sub>Or jump in a car and run them over.</sub>
</p>

<p align="center">
  <img src="docs/curve.png" alt="Turbo through a bend in the Strip" width="720"><br>
  <sub>The Strip winds left and right. Hold Shift for turbo.</sub>
</p>
<p align="center">
  <img src="docs/jump.png" alt="Flying off a ramp" width="720"><br>
  <sub>Hit a ramp at speed and fly. The landing zone ahead is always clear.</sub>
</p>
<p align="center">
  <img src="docs/crew.png" alt="Surrounded by friendly clowns" width="720"><br>
  <sub>Your clown crew follows you, rides on your car and shoots zombies.</sub>
</p>

<p align="center">
  <img src="docs/ufo-parked.png" alt="The parked UFO in the lot" width="720"><br>
  <sub>A UFO is parked in the lot. Stand next to it and press E.</sub>
</p>
<p align="center">
  <img src="docs/ufo-fly.png" alt="Flying the UFO and shooting a saucer" width="720"><br>
  <sub>Fly it down the Strip and shoot the wild saucers.</sub>
</p>

## Download (no install, no Rust needed)

Linux only. Unpack and run `clownpunk`:

| System | Download |
|--------|----------|
| Linux (64-bit) | [clownpunk-linux-x64.zip](https://github.com/noisyloop/ClownPunk/releases/latest/download/clownpunk-linux-x64.zip) |

All releases: <https://github.com/noisyloop/ClownPunk/releases> (each release also lists SHA256 checksums in `SHA256SUMS.txt`).

Note: the build is unsigned. `chmod +x clownpunk` if needed. A Linux executable can't carry an
icon, so the zip also has `clownpunk.png` and `install-shortcut.sh`: run the script once to add
ClownPunk, with its icon, to your applications menu.

[![Build](https://github.com/noisyloop/ClownPunk/actions/workflows/build.yml/badge.svg)](https://github.com/noisyloop/ClownPunk/actions/workflows/build.yml)

## Run it from source

```
cargo run --release
```

Linux needs the usual X11/OpenGL runtime libraries (`libx11`, `libxi`, `libgl`);
Music needs ALSA: `libasound2` to run and
`libasound2-dev` to build (`sudo apt install libasound2-dev` on Debian/Ubuntu).
With no sound device the game simply runs silent. Set `CLOWNPUNK_NO_MUSIC=1` to
turn the music off.

## Controls

| Key / mouse            | On the skateboard                          | In the car              |
|------------------------|--------------------------------------------|-------------------------|
| **W** / **S**          | push (accelerate) / brake                  | gas / brake, then reverse |
| **A** / **D**          | carve left / right                         | steer                   |
| **Mouse**              | look (yaw + pitch); yaw also turns the board | look around the cabin |
| **Space**              | ollie (small hop)                          | -                       |
| **Left click**         | shoot the pistol                           | -                       |
| **Shift** (hold)       | turbo: a burst of speed (tank drains, then refills) | nitro: far past top speed, works in the air too |
| **Right click** / **G**| **clown lasers** (when the power bar is full) | same, from the car   |
| **E**                  | get into the nearest car, or board the parked UFO (stand next to it) | -    |
| **F**                  | -                                          | get out of the car      |
| **Esc**                | pause / resume                             | pause / resume          |
| **R**                  | restart (pause, Game Over and Win screens) | same                    |
| **M**                  | music on / off                             | same                    |
| **Q**                  | quit (title and pause screens)             | same                    |

### Flying the UFO

| Key / mouse   | In the UFO                                              |
|---------------|---------------------------------------------------------|
| **Mouse**     | turn the UFO (yaw) and aim the cannons (pitch)          |
| **W** / **S** | fly forward / back                                      |
| **A** / **D** | strafe left / right                                     |
| **Space** / **C** (or Ctrl) | climb / descend (hold)                    |
| **Left click**| fire the current weapon (hold to keep firing)           |
| **1 / 2 / 3** or **mouse wheel** | switch weapon: cannons / spread / missiles |
| **Shift** (hold) | boost (tank drains, then refills)                    |
| **Right click** / **G** | clown lasers, same as everywhere           |
| **F**         | land (descend to about 3 m) and step out                |

## How to play

1. **Parking lot.** 6-8 zombies chase you. They are slower than your top speed
   but faster than you when you stand still, so keep moving. A zombie that
   touches you costs 1 of 3 hearts and knocks you back. 0 hearts = Game Over.
2. **Shoot** a zombie and it goes down for good. The HUD counts them.
3. Stand next to **any car** (they all have a green beacon) and press **E** to
   get in. No zombies needed.
4. **The Strip.** Groups of zombies are waiting all the way down the boulevard.
   Run them over: a moving car kills them and loses a little speed doing it.
   Barriers, vans and traffic cabinets are solid. Press **F** to get out (the
   car stops and waits) and shoot them from the board; **E** next to a car gets
   you back in.
5. **Curves.** The Strip swings left and right (S-bends and big swerves) between
   dead-straight stretches, so you steer instead of just holding W.
6. **Turbo.** Hold **Shift** to burn the turbo tank (about 3.5 s, refills in about
   6 s). In a car it takes you from 65 km/h to over 110 km/h; on the board it
   nearly doubles your speed.
7. **Ramps.** Five glowing orange-beaconed ramps sit on the straight stretches.
   Hit one at speed and the car flies (more speed = more distance). Past each
   ramp is a mint-green **landing zone**: no barriers, vans or zombies for 64 m,
   and a landing assist lines the car up with the road while you are in the air,
   so every jump ends on open road and you just keep driving. Big jumps charge
   your clown power.
8. **Your crew.** Two clowns start with you. More stand waving along the Strip
   (yellow beam, "JOIN US!"): skate or drive within about 9 m to recruit them,
   up to 8. On foot they hover around you; when you drive they climb onto the
   car (trunk, fenders, roof). Either way they shoot the nearest zombie.
9. **Clown lasers.** The power bar fills over time, with kills and with big
   jumps. When 3 or more zombies are around you, **SURROUNDED!** flashes: press
   **right click** (or **G**) and your eyes fire a ring of lasers that kills every
   zombie within 24 m, on foot or in a car.
10. **The UFO.** A purple saucer is parked in the lot (look for the purple beacon and
    the "FLY!" label). Press **E** beside it to board. Wild saucers (about 40 along the
    lot and the Strip) wander at 4-24 m. Shoot them with the UFO cannons, or even the pistol,
    for a "BOOM!" and some clown power. The saucers avoid each other and your UFO with the
    same **collision-avoidance AI** (see below), and your UFO has a **co-pilot** that runs
    it too: if you fly straight at a saucer, "CO-PILOT AVOIDING COLLISION" flashes and it
    steers you around. Press **F** low to land and step out.
11. Cross the glowing **finish arch** in a car (or fly the UFO *through* it) to win.
12. **Open sky.** The UFO can leave the map: fly sideways past the buildings (above ~30 m),
    past the lot's back wall, or over the arch. Out there "OPEN SKY!" appears and an endless
    swarm of raider saucers (6, growing to 14 as you shoot them) circles you. Raiders are
    worth 100 points, Strip saucers 50, and kills within 3 s of each other chain a combo up
    to x5. There is nothing to land on off the map, so fly back to land.
13. **Raiders fight back.** Out in the open sky the raiders shoot bolts at you. A **shield**
    soaks them (and recharges after 4 s without a hit); with the shield down every hit costs
    a heart, and 0 hearts is Game Over. Three kinds: **drones** (1 hit, shoot from afar),
    **hunters** (2 hits, stick close, worth double) and, after a while, slow **heavies**
    (5 hits, fire a spread of three, worth 4x). Shot-down raiders sometimes drop a green
    **repair** (a heart and a full shield) or yellow **missile ammo**; fly into them.
14. **Weapons.** **Cannons**: fast and accurate. **Spread**: five pellets in a cone, 55 m range,
    shreds anything close. **Missiles**: slow homing rockets with a 9 m blast that damages
    everything near it (8 max, one recharges every 5 s).
15. **Radar and markers.** While flying, the radar (bottom right, heading up) shows saucers,
    incoming bolts and pickups, and coloured dots on the screen edge point at raiders you
    can't see. Damaged raiders show a health bar; the crosshair flashes an X on a hit (red on
    a kill) and big kills freeze the game for a blink.
16. **Score and saves.** Points for every kill (zombies 10, saucers 50-100 x type x combo).
    The best score, best combo and run count are saved to `~/.local/share/clownpunk/save.txt`
    (`%APPDATA%` on Windows, or `$CLOWNPUNK_SAVE`). The Game Over and Win screens show a summary.
    **M** mutes the music and the sound effects (all synthesised in code).
17. **Buildings.** About a dozen buildings along the Strip have a glowing **door** in the
    sidewalk wall (a beacon, a sign and a floor mat; look for the tall coloured light beams).
    On foot, stand at one and press **E** to go in. There are three kinds: a **casino**
    (rows of slot machines), a **nightclub** (pulsing dance floor, bar, DJ booth) and an
    **arcade** (cabinets). Each is full of zombies; clear them all to crack the **vault**:
    +500 points, a heart, full clown lasers, missiles and shield. A building pays out once
    (its door turns green). Press **E** at the green **EXIT** door to go back out. Your crew
    comes with you.

### Real maps (Las Vegas Strip)

The road, the finish line, the jump ramps, the buildings and the doors can all come from a
map file instead of the made-up Strip. `data/vegas_strip.txt` holds the real **Las Vegas
Strip** from OpenStreetMap (c) OpenStreetMap contributors, ODbL: the real road, the real
building footprints (facades turned to the road) and real names on the doors of the big
hotels. On the title screen **V** switches between the real Strip and the made-up neon one.
If the data file is empty, the game just uses the neon Strip.

To (re)generate the data, with network access to an Overpass server:

```
tools/fetch_map.sh                       # Tropicana Ave to the Wynn
BBOX=36.09,-115.19,36.15,-115.14 tools/fetch_map.sh    # a different stretch (south,west,north,east)
CLOWNPUNK_MAP=my_map.txt cargo run --release           # play any map file
```

`tools/osm_to_map.py` does the conversion (standard library only): it fits the road's axis,
rotates the map so the Strip runs along +X, samples the centre line, and reduces each building
to its bounding rectangle with a height from the OSM tags.

### Collision-avoidance AI

Every saucer predicts its neighbours' closest approach over the next 3.5 seconds from
their relative position and velocity. If the gap would shrink inside a safety bubble,
it accelerates away from the predicted meeting point (sideways first, so head-on
saucers slide past each other), harder the closer and sooner the danger. A hard
push-apart backstop prevents hulls from ever overlapping. See `avoidance` in
`src/ufo.rs`.

## Code map (read in this order)

| File | What it does |
|------|--------------|
| `src/main.rs` | Entry point and the **fixed-timestep loop** (60 Hz ticks fed by an accumulator). |
| `src/state.rs` | The **game state machine** (`Mode`) and the per-tick simulation that connects everything: shooting, interactions, zombie contact, win/lose. Also holds the tests. |
| `src/player.rs` | **Skateboard movement**: heading vs velocity, grip and drift, ollie, mouse look, gun wobble. |
| `src/car.rs` | Arcade **car driving**, the **turbo** tank, and **ramp jumps** (height, gravity, landing assist). |
| `src/ufo.rs` | **Flying saucers**: your UFO's flight model, wild saucer wandering, and the **collision-avoidance AI** (`avoidance`). |
| `src/allies.rs` | Your **clown crew**: follow / ride / shoot. |
| `src/zombies.rs` | Zombie **AI states** (walking / dead) and bullet hit volumes. |
| `src/world.rs` | The static level: lot, the **winding Strip** (`road_z`), **ramps**, casinos, lamps, palms, obstacles. |
| `src/collision.rs` | **Collision and raycasting**: circle-vs-oriented-box push-out, ray-vs-box (slab), ray-vs-sphere. |
| `src/render.rs` | Draws the scene, first-person hands/board/dashboard, HUD and menus, using only `platform`. |
| `src/platform.rs` | **The only file that calls macroquad.** Window, input, camera, drawing, random. |
| `src/math.rs` | Tiny `Vec2` / `Vec3` / `Mat3` / `Color` so gameplay does not depend on any engine's types. |
| `src/citymap.rs` | The **real-map** loader (road centre line + building footprints) and its file format. |
| `src/interior.rs` | **Building interiors** (casino / club / arcade): floor plan, furniture, collision boxes. |
| `src/sfx.rs` | The **sound effects** (shots, booms, shield, pickups...), synthesised at startup. |
| `src/save.rs` | The tiny plain-text **save file** (best score and stats). |
| `src/music.rs` | The **punk soundtrack**, synthesised in code (distorted power chords, bass, drums) and played on a loop. |
| `src/icon.rs` | The clown **window / taskbar / .exe icon**, drawn in code. |
| `src/smoke.rs` | Optional headless screenshot test (only active with an env var). |

### Conventions

* +Y is up. Ground positions are `Vec2 { x: world X, y: world Z }`.
* A heading `yaw` points along `(cos yaw, sin yaw)`; "right" is `(-sin yaw, cos yaw)`.
  Increasing yaw turns right. Boxes use local axes x = forward, y = up, z = right.
* There is no physics library. Moving things are circles, static things are
  oriented boxes, and "physics" is: move, push out of overlaps, remove the
  velocity pointing into the surface.

### Swapping in your own engine (winit + wgpu)

Re-implement the public functions of `platform.rs` and nothing else changes:

* loop: `run`, `next_frame`, `frame_time`, `screen_size`
* input: `poll_input` (returns an `Input` of game actions, not raw keys),
  `set_mouse_captured`
* 3D: `begin_3d` (first-person camera), `begin_ui`, `world_to_screen`,
  `draw_box` (oriented box with fake face shading + distance fog, see `Mat`),
  `draw_aabb`, `draw_ball`
* 2D: `draw_rect`, `draw_circle`, `draw_ring`, `draw_text`, `text_width`
* misc: `seed_rng`, `rand_range`, `rand_chance`, `save_screenshot`, `env`

There is no lighting engine: `draw_box` bakes a fixed directional shade into
each face colour and fades colours toward the night colour with distance, which
is cheap to reproduce in a wgpu vertex shader.

### Tuning

Most feel parameters are plain constants at the top of `player.rs`, `car.rs`,
`zombies.rs` and `state.rs` (top speed, zombie speed, shot cooldown,
interaction range, ...), and `world.rs` (Strip length, obstacle density).

## Tests

```
cargo test --release
```

The tests run the real simulation without a window: shoot -> dead,
walls blocking bullets, get in any car / drive / finish,
damage and Game Over, skater top speed, roadkill, pause, and the collision maths,
plus the new features: the road's curves stay drivable, turbo speed and tank,
every ramp launches the car and lands it on the road inside the clear zone (slow,
fast and crooked approaches), an autopilot drives the whole winding Strip with
all five jumps, clown lasers (on foot and in a car), crew following / riding /
shooting, and recruiting, plus the UFO: boarding / landing, cannons and the pistol hitting saucers, and
the avoidance AI keeping saucers (and the co-pilot-assisted UFO) from ever touching.

Headless screenshot smoke test (Linux, needs `xvfb`):

```
CLOWN_AUTOSHOT=/tmp/shot xvfb-run -a ./target/release/clownpunk
```

## Known simplifications (it is a sketch)

* The renderer draws the latest simulation state without interpolating between
  fixed ticks, so on very high refresh rates motion can look slightly steppy.
* Zombie pathing is "walk at the target and slide along walls"; they can get
  stuck behind big obstacles.
* No sound, no save data, no gamepad.
