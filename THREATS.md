# Threat model

ClownPunk is a single-player, offline, open-source game. The player owns the computer, can read
this code, and can change it. So there are no hidden keys, no obfuscation, no drivers, and the game
never looks at other programs. Those would only annoy honest players.

Instead, a best score can come with **proof**: a replay file with the seed and every input. Anyone
can run it again with their own copy of the game and see whether it really gives that score.

**What "verified" means:** these inputs, played under the real rules from this starting loadout,
give this score. **What it does not mean:** that a person played them, or played them in one go.

## What we protect

| Thing | How much it matters |
|---|---|
| The "verified" label beside a best score | The one claim we make to other people. It must be right. |
| The save file | Must survive crashes, bugs and nonsense values. Its owner may edit it. |
| The player's computer | A replay is a file from a stranger. Opening one must be safe. |

## Cheats

*Prevented*: it doesn't work. *Limited*: it works, but isn't worth much. *Detected*: the score won't
verify. *Out of scope*: possible, and we say so.

| Cheat | How | Result | Why |
|---|---|---|---|
| Daily gifts from a moved clock | Set the date forward, restart, repeat | **Limited** | A gift also needs a run finished since the last one. Offline there is no clock we can trust, so this can't be fully stopped. |
| Impossible save values | `best_combo=4000000000` | **Prevented** | Every number is cut to what the game can reach. |
| Believable save values | `money=5000`, `high_score=9000` | Out of scope | It's the player's file. An edited score never gets the label. |
| Counter overflow | `runs=4294967295`, then finish a run | **Prevented** | Counters stop at their maximum instead of starting again at 0. |
| Screenshot mode | `CLOWN_AUTOSHOT=x ./clownpunk` staged a 1,900 score | **Prevented** | That mode no longer reads or writes the real save. |
| Deleting the save | A new starter pack each time | Out of scope | The same as a fresh install. |
| Copying the save, or two games at once | Spend, then put the old file back | Out of scope | Needs a server that remembers. |
| Memory edits: score | Cheat Engine, a debugger | **Detected** | The score is worked out again, not read from the file. |
| Memory edits: health, position, no cooldowns | The same | **Detected** | The replay starts clean, so the run goes differently. |
| Memory edits: money | The same | Out of scope | Money isn't part of the proof. |
| Changed game rules | Edit the source, rebuild | **Detected** | An unchanged copy of the game gets another result. |
| Forged replay: score, seed, inputs or loadout | Edit the file | **Detected** | Score and fingerprint must both match the re-run. |
| A replay made by a program | Search for good inputs, then save them properly | Out of scope | It *is* a valid run. This is how tool-assisted speedruns work. |
| Bots and aimbots | Send fake mouse and key presses | Out of scope | The game sees the same inputs as from a hand. |
| Speed hacks and slow motion | Slow the game's clock (below 10 FPS it slows by itself) | Out of scope | Every tick is still legal. A time in the file could be faked too. |
| Picking a lucky seed | Try many, play the best | Out of scope | The seed comes from the player's computer. |
| A maxed-out starting loadout | Edit the save, then play | Shown, not stopped | The loadout is in the replay and `--verify` prints it. |
| Someone else's replay as your own | Copy the file | Out of scope | Replays hold no names. |
| Changing the game to always say "verified" | Edit the source | Out of scope | It only fools that copy. Anyone else can run `--verify`. |

## Hostile replay files

| Attack | Defence |
|---|---|
| Huge file, or a device like `/dev/zero` | Only regular files, at most 4 MB |
| Claims billions of ticks | At most 432,000 (2 hours). Memory grows with real data, not with the claim. |
| NaN, infinite or giant mouse movement | Movement is a whole number of 1/16 pixels, so the format can't hold NaN |
| Unknown weapon, job, difficulty or upgrade level | Refused before anything runs |
| Cut-off file or extra bytes at the end | Refused |
| Two different files for one run | Each run has exactly one valid encoding |
| Overwriting the player's save | The simulation has no code that writes files |
| Bugs we didn't think of | Random-damage tests and a fuzz target |

## Known limits

* A replay only verifies with the same simulation version. Any change to the rules needs a new one.
* The fingerprint in a replay is a checksum, not a signature. Anyone can calculate it. Its job is to
  show that two runs really are the same, even when the score happens to match.
* Leaderboards would need a server to pick the seed, take the replay and check it there.
