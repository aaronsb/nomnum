# nomnum

A math arcade game for the Linux terminal: steer the Nommer around a grid, eat every number or sum that fits the rule, and dodge the Snarks.

![nomnum autoplay: the Nommer eats numbers that fit the rule while Snarks roam](docs/nomnum.gif)

The GIF is nomnum playing itself with `--autoplay`, recorded by `tools/record_gif.py`.

Quick mental math, but it's an arcade game! Hunt down every multiple of 7, every factor of 36, every prime, or every sum that makes 24, while the Snarks close in. Watch out for the tricky ones: 27 looks a lot like a multiple of 7, and 19+5 almost makes 25. Eat a wrong one and the game stops to show you why, so every slip teaches you something; eat a right one and the line under the board says why it was right.

To learn the times tables by heart, pick Tables. Level 1 is the 1 times table, level 2 the 2 times table, and so on up to the 12 times table at level 12; after that each level picks a table to review, the hard ones (7, 8, 9, 12) most often. You eat the table's numbers, 6×1 up to 6×12 for the 6 times table, and dodge the near misses: 43 is one off 42, 56 belongs to the 7 times table, and 78 is 6×13, one past the end. Eat a right one and the line under the board tells you the fact, `✓ 42 = 6×7`; eat a wrong one and the box tells you where it comes from: "56 is 7×8, not in the 6 times table."

To practise one operation at a time, pick Addition, Subtraction, Multiplication or Division: every number on the board is a sum (or a take-away, a times fact, a share), and you eat the ones that make the target. They start with small facts and the 2, 3, 4, 5 and 10 times tables, and work up to two-digit numbers and the 12 times table. In Multiplication and Division some numbers take a second step: `(2×3)+4` and `(3×4)−2` both make 10, so work out the brackets first, then add or take away. More of them turn up as the levels rise.

To practise the order of operations, pick Order. Every number on the board mixes two or three signs, and you eat the ones that make the target when you work them in the right order: brackets first, then × and ÷, then + and −. On a board for 14, `2+3×4` is right (3×4 first, then add 2) and `(5+2)×2` is right too, but `(2+3)×4` is a trap: it only makes 14 if you skip the brackets. It starts with + and ×, brings in − and ÷ at level 5, and three signs at level 11. Eat a wrong one and the box walks you through the order: "Multiply first: 3×4 = 12, then 2+12 = 14, not 20."

Every level brings something new: twisting maze walls, gates that open only when you solve their puzzle, power-ups hidden in secret pockets, and Snarks that learn to leap, chase and scramble the numbers. There's a ghostly Reviver that brings eaten numbers back, a bonus dash when you clear the board, and chiptune music that speeds up as the last answers run out. It's all drawn in chunky pixel art, right in your terminal.

## Install on Arch

The AUR carries `nomnum`, built from the latest release. The release tag is signed, and makepkg checks the signature before it builds. The AUR repository carries a copy of the signing key in `keys/pgp/`, so import it once from the clone:

```
git clone https://aur.archlinux.org/nomnum.git
cd nomnum
gpg --import keys/pgp/*.asc
makepkg -si
```

The key's fingerprint is `33F9B54FD2A4B6A4110749B3BA464FC9847A832A`, and this repository has the same file in `keys/pgp/`. The `PKGBUILD` in this repository is the one the AUR carries. An AUR helper such as paru or yay builds it too once the key is imported.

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
| `--mode <mode>` | Skip the menu and start this mode: `multiples`, `factors`, `primes`, `equals`, `mixed`, `addition`, `subtraction`, `multiplication`, `division`, `order` or `tables` |
| `--level <n>` | Start at level n |
| `--seed <n>` | The same boards every time |
| `--mute` | No sound at all |
| `--autoplay` | Let the computer play, game after game, until you press a key; then you are at the title screen. Works with `--mode`, `--level` and `--seed` |
| `--dump-sfx <dir>` | Write every sound effect, Snark step sound and tune as a WAV file, plus 30 s of the ambience, 3 minutes of one level's music and 12 s of a level with Snarks stepping about, then exit |

**Meet the Snarks**, on the main menu after "How to play", is a field guide to everything that moves on the board. Every kind of Snark walks an empty board, one of them wearing each extra trick's badge, with the Reviver floating by, the Helper's friend wandering about and the power-ups on a shelf along the bottom. Steer the magnifying glass over one with the arrows and press Enter to read its field notes: how fast it moves, when it first turns up, what it can learn and how to beat it, all from the game's own numbers. Esc closes the notes, and again goes back to the menu.

Cross out the wrong answers with X and every right answer you eat scores more: each cross on a wrong number adds ×0.1 to a multiplier, up to ×2, shown beside the score as `×1.3 (3 ✗)`. The count is honest, so it tells you whether a cross sits on a wrong number. But each time you put a cross on a right answer the multiplier loses ×0.2 for the rest of the level, even if you take the cross off, shown as `×1.1 (3 ✗, 1 miss)`, and it never goes below ×1. Crossing out every number to see which ones count costs more than it earns: a board has about four right answers in every ten cells and six wrong, so a cross on a number you do not know wins 0.1 six times in ten and loses 0.2 four times in ten. Cross what you are sure is wrong. A wrong number you ate does not count, even if you cross it out afterwards.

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
