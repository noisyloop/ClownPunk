<p align="center">
  <img src="docs/clown.png" alt="The clown" width="160">
</p>

<h1 align="center">ClownPunk</h1>

**ClownPunk** is a small offline first-person 3D heist game written in Rust, with a punk
soundtrack. You are a clown on a skateboard. Break into the glowing buildings along a neon
Las-Vegas-style Strip, beat whatever is going on inside and stuff your bag with loot, then
jump in a car and race it to the finish arch. Every robbery brings more cops, a heavy bag
slows you down, and if you get caught (or eaten: there are zombies too) you drop the lot.
Bank the money and spend it on upgrades between runs. An offline [anti-cheat](#anti-cheat) can
prove your best score by playing the run again.

Everything is built from boxes and rounded blobs. The textures (wet asphalt, brick,
glass, carpet, marble...) are painted in code and the music is synthesised at startup:
no asset files, no samples. The only
dependencies are [macroquad](https://crates.io/crates/macroquad) (window, input,
GL drawing, audio) and [libm](https://crates.io/crates/libm) (sines and cosines that are
the same on every computer).

## Screenshots

<p align="center">
  <img src="docs/orb.png" alt="The Honkosphere, a giant glowing eye beside the Strip" width="720"><br>
  <sub>The Honkosphere is watching. Hack it and it shows your face instead.</sub>
</p>
<p align="center">
  <img src="docs/wheel.png" alt="The big wheel over the Strip" width="720"><br>
  <sub>The big wheel. Ride it, pop the gold balloons, hide from the cops.</sub>
</p>
<p align="center">
  <img src="docs/people.png" alt="People strolling along the sidewalk" width="720"><br>
  <sub>People out for the night. Try not to run them over.</sub>
</p>

<p align="center">
  <img src="docs/title.png" alt="The ClownPunk title screen" width="720"><br>
  <sub>The title screen, over the parking lot.</sub>
</p>
<p align="center">
  <img src="docs/cops.png" alt="Two cops chasing, with what they see lit red on the road" width="720"><br>
  <sub>Wanted. The red ground is what the cops can see.</sub>
</p>
<p align="center">
  <img src="docs/heist.png" alt="The casino alarm: run for the exit" width="720"><br>
  <sub>The casino: crack the vault, set off the alarm, get out before the lockdown.</sub>
</p>
<p align="center">
  <img src="docs/drone.png" alt="Flying the drone over your own body" width="720"><br>
  <sub>The honking drone. That's you down there.</sub>
</p>
<p align="center">
  <img src="docs/shop.png" alt="The upgrade shop" width="720"><br>
  <sub>Banked loot buys upgrades.</sub>
</p>
<p align="center">
  <img src="docs/chief.png" alt="The police chief's helicopter with its searchlight" width="720"><br>
  <sub>Three stars for too long: the chief. Shoot him down.</sub>
</p>
<p align="center">
  <img src="docs/pies.png" alt="Throwing pies at faces above the pie stand" width="720"><br>
  <sub>The pie stand.</sub>
</p>
<p align="center">
  <img src="docs/skate.png" alt="Skating down the neon Strip and shooting a zombie" width="720"><br>
  <sub>Skating the neon Strip, shooting zombies with the Honker.</sub>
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
| Linux (64-bit) | [clownpunk-0.13.0-linux-x64.zip](https://github.com/noisyloop/ClownPunk/raw/main/download/clownpunk-0.13.0-linux-x64.zip) (0.13.0, newest: smooth motion on every screen, the Honker) |
| Linux (64-bit) | [clownpunk-0.12.1-linux-x64.zip](https://github.com/noisyloop/ClownPunk/raw/main/download/clownpunk-0.12.1-linux-x64.zip) (0.12.1, no more stray lines on signs and in the sky) |
| Linux (64-bit) | [clownpunk-0.12.0-linux-x64.zip](https://github.com/noisyloop/ClownPunk/raw/main/download/clownpunk-0.12.0-linux-x64.zip) (0.12.0, recorded runs, verified scores and `--verify`) |
| Linux (64-bit) | [clownpunk-0.11.0-linux-x64.zip](https://github.com/noisyloop/ClownPunk/raw/main/download/clownpunk-0.11.0-linux-x64.zip) (0.11.0, new graphics, people, the big wheel, the Sphere) |
| Linux (64-bit) | [clownpunk-0.9.0-linux-x64.zip](https://github.com/noisyloop/ClownPunk/raw/main/download/clownpunk-0.9.0-linux-x64.zip) (0.9.0, difficulty, street life, police cars, gadgets) |
| Linux (64-bit) | [clownpunk-0.8.1-linux-x64.zip](https://github.com/noisyloop/ClownPunk/raw/main/download/clownpunk-0.8.1-linux-x64.zip) (0.8.1, drone gun and money sacks) |
| Linux (64-bit) | [clownpunk-0.8.0-linux-x64.zip](https://github.com/noisyloop/ClownPunk/raw/main/download/clownpunk-0.8.0-linux-x64.zip) (0.8.0, the heist update) |
| Linux (64-bit) | [clownpunk-linux-x64.zip](https://github.com/noisyloop/ClownPunk/raw/main/download/clownpunk-linux-x64.zip) (0.4.0, the older version) |

All releases: <https://github.com/noisyloop/ClownPunk/releases> (each release also lists SHA256 checksums in `SHA256SUMS.txt`).

The zip holds one file, the game itself. There is nothing to install: unpack it and run
`./clownpunk` (`chmod +x clownpunk` if needed; the build is unsigned). On Arch it needs
`alsa-lib`, `libx11`, `libxi`, `libxkbcommon` and `libglvnd`, which a desktop normally already
has; on Wayland it runs through `xorg-xwayland`.

A Linux executable can't carry an icon, so file managers show a generic one. For the dock,
taskbar and applications menu, the game adds its own icon and menu entry when it starts
(`clownpunk.desktop` and `clownpunk.png` under `~/.local/share`). Set `CLOWNPUNK_NO_SHORTCUT=1`
to stop it doing that.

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
| **Left click**         | shoot the Honker                           | -                       |
| **Shift** (hold)       | turbo: a burst of speed (tank drains, then refills) | nitro: far past top speed, works in the air too |
| **Right click** / **G**| **clown lasers** (when the power bar is full) | same, from the car   |
| **E**                  | get into the nearest car, board the parked UFO, use what you stand next to | honk |
| **1 / 2 / 3 / 4**      | gadgets: banana peel / smoke bomb / decoy clown / cream pie | the first three, out of the back |
| **F**                  | -                                          | get out of the car      |
| **Esc**                | pause / resume                             | pause / resume          |
| **R**                  | restart (pause, Game Over and Win screens) | same                    |
| **M**                  | music on / off                             | same                    |
| **V**                  | graphics: high / low (try low if the game stutters; it's remembered) | same |
| **F3**                 | show the frame rate                        | same                    |
| **Q**                  | launch the drone (in menus: quit)          | -                       |
| **B**                  | shop (title and end screens; **Tab** turns the page, number keys buy) | same |

### Flying the drone

| Key / mouse   | In the drone                                            |
|---------------|---------------------------------------------------------|
| **Mouse**, **W A S D** | look and fly (it levels itself and coasts)     |
| **Space** / **C** | climb / descend                                     |
| **Left click** (hold) | shoot: stuns cops, drops zombies and saucers; each shot uses a little battery and makes noise |
| **Right click** / **G** | tag the cop you're aiming at: you see them through walls for 25 s |
| **E**         | honk: every cop within 40 m goes to look                |
| **Q**         | back to your body                                       |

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

### The heist

* **Rob buildings.** Beat the activity behind a glowing door and its loot goes in your bag:
  $300 for the donut shop, up to $2,500 for the museum's golden clown (which weighs 24 kg).
* **Loose cash.** Money sacks ($40, yellow light) lie in the parking lot and along the Strip.
  Skate or drive over them. Your loot shows in your left hand, or on the dash, and grows as
  the bag fills; the exact amount is on the **BAG** line, top left.
* **Weight.** The bag holds 25 kg. The fuller it is, the slower you skate (cars don't
  mind). The UFO won't lift more than 10 kg.
* **Bank it.** Cross the finish arch in a car (or a lightly loaded UFO) and the money is
  yours for good. Lose all your hearts, restart or quit and the whole bag is gone.
* **Wanted level.** Each robbery adds a star, up to 3 (the casino adds 2). More stars
  mean more and faster cops, and at 3 there are **roadblocks**: aim for the gap. Stay out of
  every cop's sight for 13 s to lose a star. The timer stops while you're in a building.
* **Cops** see 31 m ahead in a cone, but not through walls, and they hear your pistol.
  They patrol, investigate noises, chase, search where they last saw you and give up. A
  tackle costs a heart, and they drag you out of a stopped car. The pistol and the lasers
  stun them for 5 s, a car for 10 s (and another star). Your crew leaves cops alone.
* **The drone.** 45 s of battery (it recharges slowly), 120 m of range. It can fetch the gifts
  hanging from balloons ($200 each): fly them back to your body. Your body stays behind and
  can be attacked. Hit a wall at speed, or fly low past a cop, and it's wrecked for the run.
* **Upgrades.** Bigger bag, faster board, extra heart, longer turbo, bigger drone battery,
  faster drone gun, and a magnet that pulls money sacks to the drone.

### Difficulty

Press **1**, **2** or **3** on the title or end screen. The choice is remembered.

| | Cops | Zombies | Mini-games | Money you bank |
|---|---|---|---|---|
| **Easy** | fewer, 18% slower, see less far, give up sooner | 30% fewer, 20% slower | slower, 30% more time, 2 extra mistakes | 80% |
| **Normal** | the real thing | the real thing | the real thing | 100% |
| **Hard** | one more, 10% faster, see further, a tougher chief | 40% more, 25% faster | faster, 15% less time, 1 mistake fewer | 150% |

### Presents

The first time you start this version you get **$500** and some gadgets, and **$100** once a day after that, if you
finished a run since the last gift.

### Out on the street

* **Cash machines** ("SMASH ME!"): five shots, or one good hit with a car, and six money sacks fly
  out. That's a star, so grab them quickly.
* **The armored truck** drives up and down the Strip under a gold beam. Ram it: every hard hit
  drops three sacks, and the fourth wrecks it and drops eight more.
* **Pie stands**: 20 seconds of throwing pies at sliding faces, $20 a hit, and three pies to take
  away. Each stand works once a run.
* **Stunts**: the first big jump off each ramp pays $50, and flying through the ring behind it $100.
* **Drone races**: launch the drone near a "DRONE RACE" sign and fly through the first gate. All
  eight gates in 18 seconds pay $300.
* **Slot machines** in the casino: $20 of your loot a spin, up to $400 back. The house wins in the end.
* **A job** (top left) is picked for every run, such as "Smash 3 ATMs" or "Rob the bank with no
  stars". Do it and reach the arch for a $400-$1,000 bonus.

### People

* Men and women stroll along the Strip, stop to look at the sights and hang around in most of
  the buildings. They run from gunshots and zombies and dive out of the way of cars; the slow
  ones don't make it.
* They get back up after a few seconds. About one in eight calls the cops when you hurt them
  (one star, and only if you had none).

### The big wheel

* Stand at the pink gate under the wheel (on the right, just after the second ramp) and press
  **E**. A turn takes a minute; **F** gets you off early.
* Shoot the 14 gold balloons for $30 each. All of them pay $300 more. Balloons come once a run.
* No cop can see you up there, so your stars fade while you ride. It's closed at three stars.

### The Sphere

* The giant ball on the left, just after the third ramp. Its door is always there. Inside, red
  **glitches** break out all over the dome: shoot 18 of them before they grow, and don't let
  four crash.
* Win and it shows a laughing clown for the rest of the run. You get $900, no star, and every
  star you had is gone: the cops are all staring at it.

### Police cars and the chief

* At two stars **police cars** chase your car. They ram you: every third hard hit costs a heart.
  Outrun them with turbo, drop a banana, or hit them hard for a TAKEDOWN. If you're on foot they
  stop and let two officers out.
* Eight seconds at three stars brings **the chief** in a helicopter. His searchlight gives you
  away and marks where he drops donut bombs: get out of the circle. Any gun hurts him, the drone's
  too. Shoot him down (once a run) for 12 sacks and one star less.

### Gadgets and style

* **Banana peel** trips cops and spins police cars. **Smoke bomb**: nobody sees through it for 10 s,
  not even museum guards. **Decoy clown**: cops chase it for 12 s. **Cream pie** blinds a cop for 7 s.
* The shop's third page sells outfits, horns and car paint. They're just for looks.

### Everything else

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
   car (trunk, fenders, roof). Either way they shoot the nearest zombie. On foot they keep behind you, out of your line of fire.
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
    Your money, upgrades, best score, best combo and run count are saved to `~/.local/share/clownpunk/save.txt`
    (`%APPDATA%` on Windows, or `$CLOWNPUNK_SAVE`). The Game Over and Win screens show a summary.
    **M** mutes the music and the sound effects (all synthesised in code).
17. **Buildings.** Fifteen buildings along the Strip have a glowing **door** in the sidewalk
    wall (a beacon, a sign and a floor mat; look for the tall coloured light beams). On foot,
    stand at one and press **E** to go in. **Every door is a different activity**, dealt out in
    a random order each run:

    | Building | Activity | How to win |
    |----------|----------|------------|
    | Casino | **Vault Heist** | Stand by the vault for 6 s to crack it. The alarm brings guards: reach the exit within 30 s. |
    | Nightclub | **Dance-Off** | Skate onto the glowing tile before the beat runs out, 12 times (3 misses allowed). |
    | Arcade | **Shooting Gallery** | Shoot 15 zombie cut-outs sliding along the rails in 45 s. Don't shoot the clowns! |
    | Coffee shop | **Barista Rush** | Press **E** at the stations (espresso, milk, chocolate, whipped cream) in the order of the drink, then serve it at the counter. 5 drinks; customers get impatient. |
    | Bowling alley | **Clown Bowling** | Stand behind the rail, aim and **click** to roll. Knock down 30 pins with 5 balls. |
    | Skatepark | **Token Run** | Grab all 14 floating tokens in 50 s. |
    | Bank | **Laser Maze** | Get to the vault through blinking, sliding and low beams (**Space** hops the low ones). Touch one and you're back at the start. |
    | Donut shop | **Donut Drop** | Stand under the falling donuts to catch 15. Dodge the burnt ones. |
    | Wedding chapel | **Wedding Bells** | Watch and listen to the bells, then shoot them in the same order. 4 rounds, each one longer. |
    | Balloon shop | **Balloon Pop** | Shoot 20 balloons before they reach the ceiling. Not the black ones! |
    | Haunted hotel | **Night of the Clown** | Survive 45 s while the dead climb out of their coffins. |
    | Pet shop | **Chicken Chase** | The rubber chickens escaped: skate into all 8 in 60 s (corner them!). |
    | Museum | **The Golden Clown** | Sneak past four guards (you can see where they look), grab the golden clown at the far end and carry it out. Spotted 3 times and it starts over. |
    | Jewelry store | **Smash and Grab** | 20 s to smash as many glass cases as you can (**E**). You keep the share you smashed. |
    | The Sphere | **Hack the Sphere** | Shoot 18 red glitches on the dome before they crash it. 4 crashes and it starts over. |

    Each activity counts down **GET READY**, then shows its progress, time and misses under the
    objective banner. Fail and it restarts after 3 seconds. Win and you get 500 points (plus a
    bonus for time and misses to spare), a heart, full clown lasers, missiles and shield. A
    building pays out once (its door turns green). Press **E** at the green **EXIT** door to go
    back out. Your crew comes with you.

### Collision-avoidance AI

Every saucer predicts its neighbours' closest approach over the next 3.5 seconds from
their relative position and velocity. If the gap would shrink inside a safety bubble,
it accelerates away from the predicted meeting point (sideways first, so head-on
saucers slide past each other), harder the closer and sooner the danger. A hard
push-apart backstop prevents hulls from ever overlapping. See `avoidance` in
`src/ufo.rs`.

## Anti-cheat

ClownPunk is offline and open source, so you control the computer it runs on. There are no hidden
keys, no drivers, and it never looks at your other programs. Nobody gets banned and no save is ever
deleted. Instead, a best score can come with **proof** that anyone can check: a replay.

| Cheat | What happens |
|---|---|
| Editing the score, in memory or in the save | It never gets the "(verified)" label |
| Changing health, cooldowns or the rules | The replay plays out differently: `MISMATCH` |
| Editing a replay | Caught, down to a single input |
| Impossible numbers in the save | Cut to what the game can reach |
| Moving the clock for daily gifts | Each gift also needs a finished run. Offline, this can't be stopped completely |
| Bots, slow motion, a maxed-out start | **Not caught.** `--verify` does show the starting loadout |

The full list, with the reasons, is in [THREATS.md](THREATS.md).

### Verified scores

The game records what you press in every tick, 60 times a second. When you beat your best
verified score, it plays the recording again in the background. If the same score comes out, it says
**(verified)** beside your best score. Old scores stay, just without the label.

The recording is in `~/.local/share/clownpunk/save.best.v1.replay`, usually well under 200 KB.
Anyone can check it, with no window and without touching their own save:

```
clownpunk --verify save.best.v1.replay
```

| Answer | Exit code | Meaning |
|---|---|---|
| `VERIFIED` | 0 | These inputs really give this score |
| `MISMATCH` | 1 | They don't: the file or the game was changed |
| `UNSUPPORTED VERSION` | 2 | Recorded with other rules |
| `INVALID FILE` | 3 | Damaged, cut off or not a replay |

Try it on `tests/sample.replay`.

### How it works

1. **One seed, one run.** Each run gets a fresh seed before its world is built. All random numbers
   come from it, the maths gives the same result on every computer, and time moves in fixed
   steps of 1/60 second.
2. **Record the inputs, not the results.** A replay holds the seed, the starting loadout and what you
   pressed in each step: about 15 KB per minute.
3. **Play it again.** The checker works out the score itself, and a fingerprint of the
   whole run. Both must match the file.
4. **Trust nothing in the file.** Replays may come from strangers, so size, length and every value are
   checked first. Random-damage tests and two fuzz targets try to break this.

## Code map (read in this order)

| File | What it does |
|------|--------------|
| `src/lib.rs` | The program and its **fixed-timestep loop** (60 Hz ticks fed by an accumulator). `src/main.rs` only calls it. |
| `src/state.rs` | The **game state machine** (`Mode`) and the per-tick simulation that connects everything: shooting, interactions, zombie contact, win/lose. Also holds the tests. |
| `src/player.rs` | **Skateboard movement**: heading vs velocity, grip and drift, ollie, mouse look, gun wobble. |
| `src/car.rs` | Arcade **car driving**, the **turbo** tank, and **ramp jumps** (height, gravity, landing assist). |
| `src/ufo.rs` | **Flying saucers**: your UFO's flight model, wild saucer wandering, and the **collision-avoidance AI** (`avoidance`). |
| `src/allies.rs` | Your **clown crew**: follow / ride / shoot. |
| `src/config.rs` | **Every tuning number for the heist**: loot, cops, drone, upgrade prices. |
| `src/heist.rs` | The heist **rules**: loot bag, wanted level, shop, difficulty, presents, jobs, slot odds. |
| `src/cops.rs` | Cop **AI** (patrol / investigate / chase / search / return / stunned) and vision. |
| `src/drone.rs` | The **drone**: flight, battery, signal, crashing. |
| `src/state/crime.rs` | Connects all of that to the world: robberies, police response, roadblocks, tagging. |
| `src/street.rs` | **Street life**: cash machines, armored truck, pie stand, rings, drone races, dropped gadgets. |
| `src/pursuit.rs` | How **police cars** drive and how the **chief** flies. |
| `src/state/street.rs`, `src/state/pursuit.rs` | Connect those two to you, the cops and the bag. |
| `src/people.rs` | The **people**: what they look like, strolling, fleeing, diving and getting back up. |
| `src/sights.rs` | The **big wheel** and where the **Sphere** stands. |
| `src/state/sights.rs` | Connects people, wheel and Sphere to you, the cars and the cops. |
| `src/zombies.rs` | Zombie **AI states** (walking / dead) and bullet hit volumes. |
| `src/world.rs` | The static level: lot, the **winding Strip** (`road_z`), **ramps**, casinos, lamps, palms, obstacles. |
| `src/collision.rs` | **Collision and raycasting**: circle-vs-oriented-box push-out, ray-vs-box (slab), ray-vs-sphere. |
| `src/render.rs` | Draws the scene, first-person hands/board/dashboard, HUD and menus, using only `platform`. `src/render/street.rs` holds the street and police pictures. |
| `src/render/buildings.rs` | The **hotels and casinos**: windows, balconies, entrances, video walls, roofs and signs. |
| `src/render/letters.rs` | The **neon lettering** on signs. |
| `src/render/hands.rs` | **What you see of yourself** on the board: gloves, shoes and the Honker, your gun. |
| `src/render/dress.rs` | What decorates the **rooms**: panelling, pictures, lamps, chandeliers, plants. |
| `src/render/sights.rs`, `src/render/people.rs` | The wheel, the Sphere's picture shows, and the people. |
| `src/platform.rs` | **The only file that calls macroquad** (with its renderer below). Window, input, camera, drawing, random. |
| `src/platform/gfx.rs` | The **3D renderer**: collects boxes and blobs into batches, then draws mirror image, scene and glow. The shaders are the `.vert` / `.frag` files next to it. |
| `src/platform/textures.rs` | **Every texture**, painted in code, and how shiny, bumpy and wet each material is. |
| `src/math.rs` | Tiny `Vec2` / `Vec3` / `Mat3` / `Color` so gameplay does not depend on any engine's types. |
| `src/interior.rs` | **Building interiors** (fifteen themes): floor plan, furniture, collision boxes. |
| `src/activity.rs` | The **mini-game behind every door** (dance-off, barista rush, bowling, laser maze...): one small state machine per activity, fed by the game each tick. |
| `src/sfx.rs` | The **sound effects** (shots, booms, shield, pickups...), synthesised at startup. |
| `src/replay.rs` | **Replays**: recording, the file format, and `--verify`. |
| `src/state/smooth.rs` | **Smooth motion**: draws everything part of the way between two ticks, without the simulation noticing. |
| `src/state/record.rs` | The **fingerprint** that shows two runs are the same, and a robot player for the tests. |
| `src/proof.rs` | Keeps the replay of your best score and checks it in the background. |
| `src/rng.rs` | The game's own **random numbers**: one seed, one run. |
| `src/save.rs` | The tiny plain-text **save file** (best score and stats). |
| `src/music.rs` | The **punk soundtrack**, synthesised in code (distorted power chords, bass, drums) and played on a loop. |
| `src/icon.rs` | The clown **window / taskbar / .exe icon**, drawn in code. |
| `src/desktop.rs` | Linux: writes the **menu entry and icon** so desktops show the clown. |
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
* 3D: `begin_3d` (first-person camera), `begin_hands`, `begin_ui`, `world_to_screen`,
  `draw_box` (oriented box, see `Mat`), `draw_aabb`, `draw_blob`, `draw_ball`,
  `draw_panel` (flat rectangle), `draw_fan`, `draw_beacon`, `draw_disc`, `draw_shadow`, `add_light`
* 2D: `draw_rect`, `draw_circle`, `draw_ring`, `draw_text`, `text_width`
* misc: `save_screenshot`, `env`

### Graphics

**High** draws the scene upside down first (that's what the wet road and polished floors
mirror), then the scene with textures, bumps and the 24 nearest lights, then a glow around
everything neon. **Low** skips the mirror, the glow and the bumps and uses 8 lights.
A computer that can't do High uses Low by itself.

**Make it yours.** Easy places to play:

* `Tex::look` in `src/platform/textures.rs`: one line per material with its size in metres,
  gloss, mirror, bumps and puddles. Set the asphalt's last number to `0.0` for a dry night.
* **Your own textures**, without touching code: put a PNG named after the material (`asphalt`,
  `pavement`, `concrete`, `brick`, `glass`, `carpet`, `marble`, `wood`, `metal`) in
  `~/.local/share/clownpunk/textures/`, for example `brick.png`. Square pictures that tile
  work best. The game uses the picture's light and dark and keeps its own colours.
* `WORDS` and `BLADES` in `src/render/buildings.rs`: what the neon signs say (capital letters).
* `picture` in `src/render/sights.rs`: what the Sphere shows. It gets a spot on the ball
  (`u` right, `v` up) and the time, and returns a colour.
* `Look::random` in `src/people.rs`: clothes, hair and how likely each is.
* `PEOPLE...` and `WHEEL...` at the end of `src/config.rs`: how many people, how many call the
  cops, balloons and prizes.

### Changing the rules and replays

Any change to the rules, the numbers or the order of random numbers makes old replays play out
differently. The test `runs_are_the_same_on_every_computer` then fails. Raise `SIM_VERSION` in
`src/replay.rs`, write down the test's new numbers, and make a new sample with
`cargo test --release write_the_sample -- --ignored`.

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
the avoidance AI keeping saucers (and the co-pilot-assisted UFO) from ever touching. Every building
activity has a test that plays it to a win (and checks the ways to fail).

The replay tests change a recording in every way they can think of (inputs, seed, score, loadout,
cut-off files, random damage) and check that none of them verifies. To go further, with nightly
Rust and `cargo install cargo-fuzz`:

```
cargo +nightly fuzz run verify     # damaged files
cargo +nightly fuzz run inputs     # well-formed files with wild inputs
```

Headless screenshot smoke test (Linux, needs `xvfb`):

```
CLOWN_AUTOSHOT=/tmp/shot xvfb-run -a ./target/release/clownpunk
```

## Known simplifications (it is a sketch)

* The renderer draws the latest simulation state without interpolating between
  fixed ticks, so on very high refresh rates motion can look slightly steppy.
* Zombies and cops steer around single obstacles but don't plan routes, so a dead
  end can still trap them.
* No gamepad.
