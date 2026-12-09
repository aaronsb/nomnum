# nomnum

A math arcade game for the Linux terminal: steer the Nommer around a grid, eat every number or sum that fits the rule, and dodge the Snarks.

nomnum exists to make quick mental arithmetic a game. Each level shows one rule (multiples of 7, factors of 36, primes, or sums and products equal to 12), and every wrong answer stops play and explains why it was wrong. The board is drawn in sextant pixel glyphs, and the sound comes from a small built-in chiptune synth with music that speeds up when only a few answers are left.

## Play

```
cargo install --path .
nomnum
```

It needs a terminal of at least 80×24 whose font draws Unicode sextants (Symbols for Legacy Computing), such as kitty, vtium, WezTerm or foot. The first screen shows a test pattern so you can tell at once.

| Key | Action |
|---|---|
| WASD, arrows, hjkl | Move one cell |
| Space, Enter | Eat the number you're on, or close a message |
| P | Pause |
| M | Music on or off |
| N | Sound effects on or off |
| Q, Esc | Back to the menu |

Flags: `--mode <multiples|factors|primes|equals|mixed>`, `--level <n>`, `--seed <n>` (the same boards every time), `--mute`, `--dump-sfx <dir>` (write every sound and music loop as WAV).

Settings live in `~/.config/nomnum/config.toml` and high scores in `~/.local/share/nomnum/scores.json`.

## Develop

`make check` runs formatting, clippy and the tests; `make sfx` writes the sounds to `target/sfx`. [docs/design.md](docs/design.md) is the design. `tools/ansi2png.py` renders a `tmux capture-pane -e -p` capture to a PNG, drawing sextants as exact pixels, for checking screens without a sextant font.
