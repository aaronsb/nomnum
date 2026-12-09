# nomnum

A math arcade game for the Linux terminal: steer the Nommer around a grid, eat every number or sum that fits the rule, and dodge the Snarks.

![nomnum autoplay: the Nommer eats numbers that fit the rule while Snarks roam](docs/nomnum.gif)

The GIF is nomnum playing itself with `--autoplay`, recorded by `tools/record_gif.py`.

nomnum turns quick mental arithmetic into a game. Each level shows one rule (multiples of 7, factors of 36, primes, or expressions equal to 24 such as 16+8, (2+4)×4 or ½ of 48), and every wrong answer stops play and explains why it was wrong. The wrong answers are built to tempt: 27 among the multiples of 7, 19+5 when the rule is 34. The board is drawn in sextant pixel glyphs, and the sound comes from a small built-in chiptune synth whose music speeds up when only a few answers are left.

## Run it locally

You need:

- **Rust 1.88 or newer.** Install it with [rustup](https://rustup.rs) if `cargo --version` doesn't work or shows something older.
- **ALSA headers** for sound, plus `pkg-config`:
  - Arch: `sudo pacman -S alsa-lib pkgconf`
  - Debian / Ubuntu: `sudo apt install libasound2-dev pkg-config`
  - Fedora: `sudo dnf install alsa-lib-devel pkgconf-pkg-config`
- **A terminal of at least 80×24 whose font draws Unicode sextants** (Symbols for Legacy Computing), such as kitty, WezTerm, foot or vtium. The game's first screen shows a test pattern so you can tell right away. If your terminal draws sextants but shows the small orange hill under the Nommer as boxes, it lacks the smooth mosaic glyphs from the same block: turn off "Smooth edges" in Settings.

Then:

```
git clone https://github.com/aaronsb/nomnum.git
cd nomnum
cargo run --release
```

The first build takes a minute or two. To install it as a `nomnum` command instead, run `cargo install --path .` from the same folder.

On a PipeWire or PulseAudio desktop the sound works through their ALSA layer with no setup. The first screen lets you pick an output device, or "No sound".

## Keys

| Key | Action |
|---|---|
| WASD, arrows, hjkl | Move one cell |
| Space, Enter | Eat the number you're on, or close a message |
| X | Cross out the number you're on, or clear the cross |
| P | Pause |
| M | Music on or off |
| N | Sound effects, the Snarks' steps included, on or off |
| Q, Esc | Back to the menu |

## Options

| Flag | Effect |
|---|---|
| `--mode <multiples\|factors\|primes\|equals\|mixed>` | Skip the menu and start this mode |
| `--level <n>` | Start at level n |
| `--seed <n>` | The same boards every time |
| `--mute` | No sound at all |
| `--autoplay` | Let the computer play, game after game, until you press a key; then you are at the title screen. Works with `--mode`, `--level` and `--seed` |
| `--dump-sfx <dir>` | Write every sound effect, Snark step sound and tune as a WAV file, plus 30 s of the ambience, 3 minutes of one level's music and 12 s of a level with Snarks stepping about, then exit |

"Difficulty" in Settings picks Normal, Hard or Extra hard. Hard gives the Snarks their extra tricks sooner and brings the Reviver, which un-eats numbers; on Extra hard the tricks come sooner still, and a wrong answer hatches into a Snark a few seconds after you step off it. The mode screen shows the difficulty, and each high score says which one it was played on.

Every Snark makes a small sound of its own as it steps, so you can hear one coming. "Music", "Ambience" and "Effects" in Settings turn the tunes, the quiet wind, footsteps and creaks between them, and the sound effects (the steps among them) on or off one by one; M and N do the music and the effects during play. With the music off and the ambience on, the ambience still plays between where the tunes would be.

Leave the title or a menu screen alone for 30 seconds and the computer plays a short demo game, with the sound effects off; press any key to get back to where you were.

Hints are on by default: stand still for a few seconds and the Nommer may peek at a right answer nearby. Turn them off with "Hints" in Settings.

The board is 6×5 cells on any terminal. "Board size: Large" in Settings fills a big window instead, for much longer levels; it applies from the next game.

Settings are saved in `~/.config/nomnum/config.toml` and high scores in `~/.local/share/nomnum/scores.json`.

## Develop

`make check` runs formatting, clippy and the tests. `make sfx` writes the sounds to `target/sfx`. [docs/design.md](docs/design.md) is the design. `tools/ansi2png.py` renders a `tmux capture-pane -e -p` capture to a PNG with sextants drawn as pixels, for checking screens on a machine without a sextant font. `tools/record_gif.py` records an `--autoplay` game in a private tmux server and writes `docs/nomnum.gif` (made with `tools/record_gif.py --seed 1 --mode mixed --level 6 --secs 20 --skip 1.5`).

## License

[MIT](LICENSE)
