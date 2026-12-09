# nomnum design

nomnum is a math arcade game for the Linux terminal, written in Rust on ratatui (crossterm backend) and cpal. You steer the Nommer around a grid, eat every cell that fits the rule shown above the board, and dodge Snarks that wander in from the edges. It exists to build quick mental arithmetic in a player around 12–13 years old, so every wrong answer explains itself.

It must run well in kitty and in vtium (a Linux-console terminal that draws Symbols for Legacy Computing glyphs, including sextants, with its own sprite font). The game is original: its own names, sprites, sounds, title screen and text. It does not reproduce any existing game's characters, art, music or level data.

## Goals

- Plays in any modern Linux terminal at 80×24 or larger; installs with `cargo install`.
- Teaches: every wrong answer shows why it was wrong.
- Degrades cleanly: works with no sound device and without truecolor.
- Non-goals for v1: mouse support, network play.

## Gameplay

The board is a grid of cells, each holding a number or an expression. It is 6 columns × 5 rows by default, whatever the terminal size ("Board size: Normal" in Settings, `board = "normal"`); "Large" (`board = "large"`) instead fills the window with as many cells as fit, which makes each level much longer. The setting is read when a game starts, so a change applies from the next game, including one started with `--mode`. A rule sits above the board. A level is cleared by eating every cell that fits the rule.

| Mode | Rule shown | Correct examples | How it gets harder |
|---|---|---|---|
| Multiples | MULTIPLES OF 7 | 21, 56 | n runs 2–5 at level 1, up to 12; values up to 12n |
| Factors | FACTORS OF 36 | 4, 9, 18 | targets start at 12–30 and rise to 100 |
| Primes | PRIMES | 13, 29 | range 2–29 at level 1, widening to 2–150 |
| Equals | EQUALS 12 | 7+5, 3×4, 36÷3 | + only at level 1; −, × and ÷ join at levels 2, 3 and 4 |
| Mixed | rotates through the four, one per level | — | as above |

**Board generation.** About 40% of cells are correct, with at least 7 correct per 30 cells (scale for larger boards). Wrong values come from the same range so they look plausible, such as near-miss expressions in Equals (8+5 when the target is 12). Equals expressions use whole numbers only: no negative results, ÷ only when it divides evenly. Labels must fit in 9 columns.

**Moving and eating.** Each key press moves the Nommer one cell (no wrap at edges). Space or Enter eats the cell it sits on. Eating an empty cell does nothing.

- Correct: the cell empties; score += 5 × level.
- Wrong: lose a life, play freezes, and a box explains the mistake. The wrong value stays on the board. Through level 5 (`marks.auto_mark_through_level` in `nomnum-tuning`), closing the box crosses that number out with a red X, a proven mark; from level 6 on the number is left as it was.

**Crossing out.** X crosses out the number the Nommer stands on, like a flag in minesweeper, and X again clears the cross; it does nothing on an empty cell, on a proven mark, or outside play. A crossed-out number cannot be eaten: Space does nothing there, with no sound and no life lost. Crossing out scores nothing and costs nothing. A guess draws a small grey X in the cell's sprite space and a proven mark a red one; either way the label is dimmed to grey, and sprites draw over the X. A Scrambler that replaces a number clears its cross, either kind, and clearing a level clears them all. Crosses do not affect hints: a crossed-out right answer can still catch the Nommer's eye.

Example explanations:

- 15 is not a multiple of 4: 4×3 = 12 and 4×4 = 16.
- 20 is not a factor of 36: 36 ÷ 20 = 1 remainder 16.
- 1 is not prime: a prime has exactly two factors, 1 and itself.
- 9 is not prime: 9 = 3×3.
- 8+5 = 13, not 12.

**Levels and lives.** Clearing a level scores a bonus of 25 × level. Every third level ends with a short intermission. Start with 3 lives, earn one more every 1,000 points, hold at most 6.

**Hints.** On by default ("Hints" in Settings, `hints` in the config file). While playing, when a correct cell lies within 3 moves of the Nommer (Manhattan distance; its own cell counts as 0) and the Nommer has stood still for a random 2–5 s, its eyes look toward the nearest such cell: left, right, up or down, along the axis where the cell is farther, sideways on a true diagonal, and down at a correct cell it stands on. On a tie the eyes keep their current cell if it is still among the nearest, else take the first in reading order. Any move, even one blocked at the edge, and any eat make it look ahead again and restart the wait with a new random length; the wait freezes outside play. If the cell it looks at is eaten or scrambled, it looks at the next nearest, or ahead if none is in reach. The wait is drawn from a random stream of its own, seeded from the game seed, so hints never change the boards or the Snarks. The radius and the wait's range are in `nomnum-tuning`.

## Snarks

Snarks enter from the board's edges; one touch costs a life. A new type joins at each of the first four levels.

| Snark | Colour | Behaviour | First level |
|---|---|---|---|
| Drifter | red | Enters and crosses the board in a straight line, then leaves | 1 |
| Hopper | magenta | Hops at random for about 10 moves, then exits by the nearest edge | 2 |
| Stalker | yellow | Steps toward the Nommer 80% of the time; moves at 1.4× the base step interval so it can be outrun | 3 |
| Scrambler | cyan | Wanders at random and replaces each number it leaves with a new one (new value drawn by the board generator for the current rule) | 4 |

**Entry warning.** A flashing marker shows at the board edge by the entry cell 1.5 s before a Snark steps in. A Snark is never queued to enter at the Nommer's cell.

**Collision.** A Snark stepping onto the Nommer, or the Nommer walking into a Snark, costs a life. All Snarks then leave the board and the spawn timer restarts.

**Difficulty**, with level L:

- Most Snarks on the board at once: min(1 + ⌊L/2⌋, 5)
- Seconds between spawns: max(2.5, 8 − 0.6L), ±20% jitter
- Seconds per Snark step: max(0.35, 1.1 − 0.07L)

## Graphics

The board is drawn as a pixel image and packed into terminal cells with sextant glyphs (U+1FB00–U+1FB3B; each cell is 2×3 pixels). The sextant set lacks the empty, full, left-half and right-half patterns; use space, █, ▌ and ▐ for those. No fallback glyph set: a startup check shows a test pattern so the player can tell at once whether their font draws sextants.

**Two-colour cell packer.** Per frame:

1. Draw the scene into an indexed-colour framebuffer at sub-cell resolution: grid lines, cell backgrounds, sprites.
2. For each terminal cell, read its 6 pixels, pick the two most common colours, snap every pixel to the nearer of the two.
3. Turn the on/off pattern into a glyph, first colour as foreground, second as background.

A cell holding three or more colours loses detail; sprites keep at most two colours per cell where it counts (eyes, mouth). The board colour under a sprite is the second colour, so sprites blend in with no box.

**Menu wallpaper.** The title and the menu screens (mode select, how to play, high scores, settings) draw a faint wallpaper of large pixel math symbols (`+ − × ÷ = √ π %` and digits) in two very dark greys, from a fixed seed so a given window size always looks the same. Symbols keep clear of every block of text, every menu choice in any selected state, and the logo, so text always sits on plain black. The play screen and the startup check have none, and 16-colour terminals skip it because their greys are too bright.

**Smooth edges.** An optional last step of the packer, on by default ("Smooth edges" in Settings, `smooth` in the config file). Where a diagonal edge crosses a cell, the cell can use a smooth mosaic glyph (U+1FB3C–U+1FB67) instead of a sextant. Each of those splits the cell along one straight line between points of its 2×3 lattice and is still two colours, so the swap happens only in a cell whose two colours are exactly the two sides of the edge; a three-colour cell keeps its sextant. The framebuffer keeps a per-pixel hint that says where to try. Sprite art marks outline pixels with `/` (an edge rising to the right) or `\` (falling); a marked cell takes the mosaic that best matches its own pixels and runs the marked way. Sprites use their marks only while at rest, so a moving sprite draws plain sextants and its edges do not flicker. The test pattern is hinted for automatic detection instead: a cell gets a mosaic only when the line, extended, agrees with the pixels around the cell, as it does along a staircase that continues across the cell; a lone notch such as an eye keeps its sextant. The title logo is never smoothed: its N and M diagonals came out uneven with mosaics. With the setting off the output is byte for byte the plain sextant renderer's. The test pattern then also shows a short row of mosaics, so a terminal that draws sextants but not mosaics shows that too.

**Layout.** At 80×24 the board is 6×5 grid cells, 60 columns × 20 rows. Each grid cell is 10 × 4 terminal cells (20 × 12 sextant pixels). Grid lines are 1-pixel lines in the framebuffer, not box-drawing characters. In each grid cell the top 3 rows are pixel space for sprites and the bottom row is the number or expression as crisp text. A status line above the board shows level, score and lives, plus the rule line; a message line sits below.

**Startup check.** At launch, measure the terminal and check that a board fits (6×5 needs 80×24). Each game then lays its board out for that launch size: the normal 6×5 grid (`board.normal_grid` in `nomnum-tuning`), centred, or with the Large setting as many grid cells as the space allows. Draw a sextant test pattern in the same screen, with a row of smooth mosaics when smooth edges are on. If it doesn't render, the player can exit and read a short note on getting a font and terminal that draw sextants (kitty, vtium, WezTerm, foot, or a font such as Iosevka / Cascadia that carries Legacy Computing).

**Resizing during play.** A low-frequency check re-reads the terminal size. Smaller than launch: pause and ask for the window to be restored. Larger: keep playing, show a notice. The board keeps its layout either way. The check compares against the launch size even when a Normal board would fit a smaller window, which keeps the rule simple.

**Sprites and motion.** Sprites are small bitmaps at sextant resolution, stored as text art in the source (`..##..` rows with a palette key). Nommer: idle plus two chomp frames. For hints, the art shows the eyes looking ahead and the code names each frame's eye whites; the four looks are made from that by moving the pupils one pixel inside the whites (sideways they slide to the side they look toward, down they sink behind the lower lid). The whites, the outline and its smoothing marks stay put, and the gaze shows only while the Nommer rests. While it walks, the Nommer grows little legs: two walk frames, swapped on each move, 3 pixels tall under its face, so at rest in a cell they reach into the label row and sprite pixels win over the label while they are out: mid-stride a short number still shows between the feet, and the other frame covers it. They stay out for a short linger after it stops (0.3 s, `timings.legs_linger_secs` in `nomnum-tuning`), then tuck away and the whole number shows again. A move during the linger keeps them out; eating leaves them alone; the linger freezes outside play. The Nommer counts as resting, for smoothing and the gaze, only once its legs are tucked, so the legs never need smoothing marks, and a resting Nommer draws exactly as it did before it had legs (the smoothed board golden was captured before). The title logo's Nommer has no legs: it chomps along a logo with no room under it. Each Snark: two walk frames. Game logic stays on the grid; rendering interpolates sprites between cells over 100 ms for the Nommer and over each Snark's step time. Sprites cross label rows while moving; the pixels win for those frames. Render at 30 fps; ratatui only writes changed cells.

**Colour.** Default palette: 16 colours in the spirit of 1980s home-computer low-res palettes. 24-bit colour when `COLORTERM` is `truecolor` or `24bit`, otherwise nearest of the 256 xterm colours, otherwise 16 ANSI colours. An optional green-screen theme draws everything in shades of phosphor green.

**Board schemes.** Each level recolours the board, the way old Atari games recoloured the playfield, so a new level feels new. A scheme sets the board, its grid lines and its ghost, a shade two thirds as bright as the board (`scene::GHOST`). Nothing draws in the ghost shade yet; it is defined per scheme for the faded copies of eaten numbers that come next. The framebuffer always holds the same three palette indices for these roles and the palette, given the level's scheme, says what colour they are, so every scheme draws the same pixels and glyphs and only those three colours change. Sprites, warnings, crosses and labels keep their colours. Level 1 is scheme 0 and the levels then go through the schemes in a fixed rotation (`scheme::for_level`), so consecutive levels always differ; the change lands with the "Level N" intro, which already shows the new board behind it.

| # | Scheme | Board | Grid lines | 256 colours (board, grid) |
|---|---|---|---|---|
| 0 | deep blue | `#1C1E6A` | `#345ED8` | 17, 62 |
| 1 | rust | `#4E220C` | `#A0541E` | 52, 130 |
| 2 | sea teal | `#004030` | `#1A8466` | 17, 30 |
| 3 | plum | `#46185A` | `#8A48B8` | 53, 97 |
| 4 | moss | `#263A0A` | `#5E8E22` | 54, 98 |
| 5 | maroon | `#501428` | `#A0384E` | 52, 131 |

Scheme 0 is the original deep blue, byte for byte. Every board is dark and saturated. A test holds each scheme to a readability rule at every depth that shows it: the CIE76 colour difference (ΔE) between the board and each sprite and marker colour (the Nommer, the four Snarks and their warnings, eye whites, black pupils and mouths, red eyes, both crosses) is at least 30, labels keep a contrast ratio of at least 7 and dimmed labels at least 4.5. The black pupils and the grey X rule out a charcoal board, and xterm's dark cube rules out several hues in 256 colours: there rust and maroon share xterm's dark red, sea teal borrows the blue board with teal grid lines and moss borrows violet, and the next level still always differs. The green-screen theme steps the board's brightness instead of its hue: scheme k shows green level k mod 3, the original green board and two darker ones, held to a looser rule (ΔE 20, dimmed labels 4.0) because one hue leaves only brightness to differ, and the original green board measures just above those. Sixteen colours have no dark colours to choose from and the green screen in 256 colours no dark greens, so both keep scheme 0 for every level.

## Sound

Hard-edged retro bleeps from a tiny built-in synth: square, pulse with duty cycle, sawtooth, triangle, plus noise. Each effect is a short sequence of steps (waveform, pitch fixed or linear sweep, length), written in code. Notes start and stop at full level, no attack-decay envelope (a 1–2 ms click guard at boundaries is fine). Waveform edges band-limited with PolyBLEP. A few voices summed, then master volume and mute. cpal is the only audio dependency (plus rtrb for the lock-free queue).

| Event | Sound |
|---|---|
| Move | One soft click |
| Correct eat | Two quick rising blips |
| Wrong eat | Low falling buzz, about 300 ms |
| Snark warning | Two short high chirps |
| Caught by a Snark | Long downward sweep |
| Level clear | A short rising run of 5 notes |
| Extra life | Fast trill |
| Intermission | A short original tune (8–16 notes) |

**Music.** Background music uses the same instruments: triangle bass, pulse lead, noise drums, on 4 voices of its own so effects never cut it off, mixed below the effects. The title screen loops the title tune. In play a director runs each level as a series of sections:

1. A tune from a pool of nine original 8–16 bar tunes, played once or twice through. They vary in key, major or minor, tempo (104–136 BPM) and feel: bright, bouncy, marching, mysterious, sneaky, a lazy swing, an adventure.
2. An ambient stretch of 15–40 s.
3. A different tune: never one of the last two played.
4. Ambience again, and so on.

Every level begins with a fresh tune, and its choices come from a seed made from the game seed and the level number, so `--seed` repeats each level's choices, except that a level never opens with one of the last two tunes played. Each game starts with none remembered, so the same seeds open the same way every game. The ambience is a sparse, quiet bed in the last tune's key, about a seventh of a tune's loudness. It has four parts:

- a soft triangle drone on the tonic, now and then the fifth, held 5–9 s and faded in and out in a few volume steps;
- short arpeggio blips at random 1–4 s gaps, with an occasional chirp;
- now and then a wind gust, or a few footsteps walking by. A gust is noise whose sample-and-hold rate drifts from rumble to hiss under a stepped swell of 1–3 s. A walk is 4–8 soft low thumps at about two steps a second, sometimes fading in and out as if passing;
- rarely, a short wobbly creak on a narrow pulse.

Each note still starts and stops hard. Nothing in the ambience runs past its end, so the next tune starts clean. The director's numbers are in `audio/director.rs` and the ambience's in `audio/ambience.rs`. They are sound, not game rules, so they stay out of the tuning crate.

When 3 or fewer correct cells are left, Hurry starts. A tune plays about 20% faster with an extra arpeggio layer, and the ambience's blips come twice as often. The next level starts Calm again. The whole director holds still while the game is paused or an explanation box is up; held music fades out in about 2 ms, and back in on resume, to avoid a click. Under an explanation box a quiet cue of its own plays on two more music voices: half a second after the effects fall silent, a slow triangle arpeggio in F major at 76 BPM steps up to about the ambience's loudness and loops until the box closes, then fades out in 30 ms (`music_reflect.wav` plays a wrong eat through it). `--dump-sfx` also writes each tune, calm and hurry (`music_play_<n>_*.wav`), 30 s of ambience (`music_ambient.wav`), and 3 minutes of one level's director (`music_level_sample.wav`).

**Output.** cpal, ALSA by default (PipeWire desktops route it via pipewire-alsa); a `pipewire` cargo feature enables cpal's native backend. The game thread sends sound events over a lock-free ring buffer; the cpal callback runs the synth with no locks or allocation. With no audio device the game runs silent and the status line shows "sound off". `--mute` silences everything; M toggles music and N toggles effects, and both choices are saved. `nomnum --dump-sfx <dir>` writes each effect as a WAV.

**Device choice.** At startup, enumerate the output devices and let the player pick one. The choice is saved in config and preselected next time.

## Architecture

Single binary, in a Cargo workspace with one library crate beside it. Input and game logic share the main thread with the renderer; sound runs on cpal's callback thread and only reads from the queue.

**Where the numbers live.** Every game-rule number is in the `nomnum-tuning` crate (`crates/nomnum-tuning`): scoring, lives, board generation, each mode's ranges, each Snark kind's behaviour, the difficulty curves, the phase timings and the Hurry threshold. `Tuning::default()` is the game as this document describes it. The formulas that combine those numbers with the level, such as `max_snarks(level)` and `spawn_gap(level)`, are methods on `Tuning`, beside their numbers. The game holds the `Tuning` it was started with (`GameConfig::tuning`) and reads every rule number from it, so `game/` keeps only the logic. Rendering, palette, sound and layout numbers are not game rules and stay with their code. A test plays seeded games with scripted input and compares a digest of the whole state against values recorded before the numbers moved.

**Main loop.** Poll input until the next tick. Advance the game in fixed 1/60 s steps. Render at 30 fps.

| Module | Owns |
|---|---|
| `crates/nomnum-tuning` | every game-rule number and the formulas over them, in one `Tuning` struct (serde-ready, each field documented in its unit) |
| `game/` | rules, board generation, Nommer, Snarks, scoring, phases. Pure logic, no terminal or audio code; reads its numbers from `Tuning`. |
| `gfx/` | framebuffer, cell packer, sprites, palette, board widget, sextant test, title logo |
| `audio/` | oscillators, effect sequencer, cpal output, device list, WAV dump |
| `ui/` | screens, status line, key mapping |
| `app.rs` | main loop, screen state machine, resize check |
| `store.rs` | config and high scores |
| `cli.rs` | flags |

## Screens, controls, settings

Screens: startup check (sextant test + audio device pick), title (animated sextant-pixel logo and menu), mode select, level intro, play, pause, intermission, game over with name entry, high scores, how to play, settings.

| Key | Action |
|---|---|
| Arrows, WASD, hjkl | Move |
| Space, Enter | Eat |
| X | Cross out a number, or clear the cross |
| P | Pause |
| M | Music on or off |
| N | Sound effects on or off |
| Q, Esc | Quit to the menu (asks to confirm) |

Files (XDG): `~/.config/nomnum/config.toml` with `color = "auto" | "truecolor" | "256" | "16"`, `theme = "color" | "green"`, `volume = 0.0–1.0`, `music = true|false`, `sfx = true|false`, `smooth = true|false`, `hints = true|false`, `board = "normal" | "large"`, `audio_device = "<name>"`; `~/.local/share/nomnum/scores.json`, top 10 per mode with name, score, level, date.

Flags: `--mode`, `--level`, `--seed` (repeatable boards), `--mute`, `--dump-sfx <dir>`.

## Testing

- Unit tests for each rule mode and board generation, including the minimum correct-cell count.
- Packer tests: known pixel patterns map to the expected glyph and colours.
- Screen snapshots with ratatui's `TestBackend`, fixed seed.
- Audio checked by ear from `--dump-sfx` WAVs; unit tests for sequence lengths and no NaN/clipping.
