# nomnum design

nomnum is a math arcade game for the Linux terminal, written in Rust on ratatui (crossterm backend) and cpal. You steer the Nommer around a grid, eat every cell that fits the rule shown above the board, and dodge Snarks that wander in from the edges. It exists to build quick mental arithmetic in a player around 12–13 years old, so every wrong answer explains itself.

It must run well in kitty and in vtium (a Linux-console terminal that draws Symbols for Legacy Computing glyphs, including sextants, with its own sprite font). The game is original: its own names, sprites, sounds, title screen and text. It does not reproduce any existing game's characters, art, music or level data.

## Goals

- Plays in any modern Linux terminal at 80×24 or larger; installs with `cargo install`.
- Teaches: every wrong answer shows why it was wrong.
- Degrades cleanly: works with no sound device and without truecolor.
- Non-goals for v1: mouse support, network play.

## Gameplay

The board is a grid of cells, each holding a number or an expression. It is 6 columns × 5 rows by default, whatever the terminal size ("Board size: Normal" in Settings, `board = "normal"`); "Large" (`board = "large"`) instead fills the window with as many cells as fit, which makes each level much longer. The setting is read when a game starts, so a change applies from the next game, including one started with `--mode`. A rule sits above the board, after its badge: `×7 MULTIPLES OF 7`. A level is cleared by eating every cell that fits the rule; in Mixed, every cell that fits its own badge.

| Mode | Rule shown | Correct examples | How it gets harder |
|---|---|---|---|
| Multiples | MULTIPLES OF 7 | 21, 56 | n runs 2–5 at level 1, up to 12; values up to 12n. Tables with a digit tell (2, 5, 10, 11) are warm-ups on levels 1–2 and rare after |
| Factors | FACTORS OF 36 | 4, 9, 18 | targets with at least 8 divisors, 24–48 at level 1, rising to 100 |
| Primes | PRIMES | 13, 29 | range 2–29 at level 1, widening to 2–150 |
| Equals | EQUALS 24 | 16+8, 4×6, (2+4)×4, ½ of 48 | a new tier of expression joins at levels 3, 5 and 7 (see below) |
| Mixed | ×7 MULTIPLES OF 7 · ÷36 FACTORS OF 36, a legend of the badges on the board | 21 wearing ×7, 9 wearing ÷36 | two kinds of badge at first, four from level 5 (see below); each kind as its own mode |

**Board generation.** About 40% of cells are correct, with at least 7 correct per 30 cells (scale for larger boards). Problem builders make every cell: a builder takes the target, a difficulty tier and a random stream, and returns a right answer or a wrong one built to tempt, each checked by evaluation before it is used. Equals expressions use whole numbers only: no step below zero, ÷ and ½ only when they come out even. Labels must fit in 9 columns. The rule, the board and the values a Scrambler leaves draw from a random stream of their own, seeded from the game seed, so how boards are made never shifts the Snarks.

**Builders and recipes.** A level's recipe (`recipes` in `nomnum-tuning`) lists the builders its cells come from, with weights, from a given level on; the newest tier weighs most. When a builder can't reach a target (make-ten for 9, say), the cell goes to another builder of the recipe. The Equals builders, with examples for 24:

| Tier, from level | Builders |
|---|---|
| 1, level 1 | make-ten `16+8`, near doubles `12+12` `11+13`, subtract-to-target `30−6`, times fact `4×6`, division fact `72÷3` (small divisors) |
| 2, level 3 | compensation `19+5` `33−9` `29−5`; division facts reach larger numbers |
| 3, level 5 | three terms `10+10+4` `30−8+2`, multiply then add `5×4+4`, brackets `(2+4)×4` |
| 4, level 7 | squares and halves `5²−1` `½ of 48` |

An Equals board always draws from at least two builders, and its target is one that the recipe's heaviest builders can reach. Its wrong answers take a builder's own shape with one slip: an operand off by one or two (`4×7`), a swapped operator (`4+6`), a carry slip (`19+5` shown for 34), or doubling where the label halves or squares (`½ of 12`, `12²` for 24). A wrong answer lands between a third and about twice the target, so it can pass for it; doubling slips are exempt. All four operations appear from level 1.

Multiples, Factors and Primes keep bare numbers, since an expression would give the answer away. Their right answers come from the rule, each distinct one dealt before any repeats: a Factors board leaves out the target, and 1 joins now and then (once), or always when the target's other factors fall short of the board's minimum. A rule with fewer distinct answers than the board's share gets fewer right cells, down to the minimum; on a 6×5 board no answer repeats, while a much larger board can repeat some to reach its minimum. Their builders are the tempting wrong answers: for MULTIPLES OF 7, 27 next to 28, 44 next to 42, or 48 from the 6s and 8s; for FACTORS OF 36, 8 (a factor of 32) or 24 (a multiple of the factors 4 and 6); for PRIMES, odd composites such as 21, 27, 51 and 91, squares of primes such as 49, even numbers, and 1. The recipes also weight the rule's number: the Multiples table, and Factors targets, where ones whose factors run to 5s and 10s (40, 60, 100) weigh less than ones like 36, 42, 48 and 72.

**Mixed and badges.** A Mixed board deals several kinds of rule at once, and every cell wears a badge with the rule it must fit: `×7` for multiples of 7, `÷36` for factors of 36, `=12` for an expression worth 12, and for primes a P drawn in pixels, written `P` in text. A cell is right if it fits its own badge, so 21 is right wearing ×7 and wrong wearing ÷36 or P on the same board. Every badge of a kind on one board shows the same number: one ×n, one ÷t and one =t a board. Which kinds a level deals is in `mixed` in `nomnum-tuning`: multiples and equals on levels 1 and 2, factors joining at level 3 and primes at level 5, so two kinds at first, three, then all four; `Tuning::validate` holds each stage to two to four different kinds, starting at level 1 and rising. Each kind's number is drawn as its own mode draws it at that level, by the same recipe weights, and its cells come from that mode's dealer and builders, so a ×7 cell is as hard as a cell of MULTIPLES OF 7 at that level. A badge has room for two digits, so Mixed draws its numbers from those up to `mixed.badge_max` (99): the defaults leave out only FACTORS OF 100, which Factors itself reaches from level 8. The board's cells are shared out between the kinds as evenly as they divide, in a random order, and each kind gets the board's share of right answers (drawn once for the board) and at least the minimum for the cells it has, so every kind has right and wrong cells. The level intro lists each badge with its rule on a line of its own, and a wrong eat's explanation starts with the eaten cell's badge and follows its rule: "÷36 badge: 21 is not a factor of 36: 36 ÷ 21 = 1 remainder 15." A Scrambler rewrites a cell under the badge it wears. A ghost wears no badge, and a crossed-out cell's badge dims with its label. A single mode's cells wear no badges; its badge shows in the rule line and the level intro, never on a cell.

**The rule line** is a legend of the rules on the board, each after its badge, in its badge colour: `×7 MULTIPLES OF 7 · ÷36 FACTORS OF 36`. It takes the widest form that fits the line: every rule in full; then each rule's name without the number its badge already shows (`×12 MULTIPLES · ÷96 FACTORS · P PRIMES · =60 EQUALS`); then the badges alone. On the 60-column line of an 80-column screen two and three kinds fit in full and four take the shorter form.

**Maze walls.** From level 2 the board grows walls. A wall stands on a grid line between two neighbouring cells, never in a cell, so every cell keeps its number. Level 1 has none; at level L ≥ 2 a share of 0.08 + 0.02 × (L − 2) of the inner edges (the grid lines between two cells), at most 0.24, holds a wall, rounded to the nearest whole wall: on a 6×5 board, which has 49 inner edges, 4 walls at level 2, 6 at level 4, and from level 10 on 12. The numbers are in `walls` in `nomnum-tuning`, which refuses a share above 0.35 or a first wall level below 2. Walls are dealt in a random order and one that would cut the board in two is skipped, so every cell can always reach every other. The board's outer edge is never a wall: Snarks still come and go through it. Walls come from a random stream of their own, seeded from the game seed, so the cells are dealt exactly as they were before walls; a cleared level deals new walls with its new board. A wall is one edge with a key either side can look up (`Walls::blocked(cell, direction)`), so a later gate, a wall that holds a problem and can open, is a wall edge with state of its own. A Jumper's leap (see Snarks) goes over walls and reads no edge at all.

**Moving and eating.** Each key press moves the Nommer one cell (no wrap at edges). A wall stops it like the board's edge: no move and no sound. Space or Enter eats the cell it sits on. Eating an empty cell does nothing.

- Correct: the cell empties; score += 5 × level.
- Wrong: lose a life, play freezes, and a box explains the mistake. The wrong value stays on the board. Through level 5 (`marks.auto_mark_through_level` in `nomnum-tuning`), closing the box crosses that number out with a red X, a proven mark; from level 6 on the number is left as it was. On Extra hard the number is also armed to hatch into a Snark (see Difficulty).

**Ghosts.** A correct eat leaves the cell's label behind as a faint "ghost", drawn in the board scheme's ghost shade on the board, in the same place a live label sits; the Nommer and Snarks draw over it as over any cell. A wrong eat leaves none (its explanation and cross are unchanged). A ghost cell counts as empty: Space does nothing on it, X does nothing, it is not counted in the cells left to eat, hints never look at it, and a Scrambler leaving it leaves it empty. The board keeps the eaten value behind each ghost, and a Reviver (see Snarks) restores one to the live right answer it was, label, rule and badge alike, which can be eaten again for points. Clearing a level, and so a new board, clears every ghost.

**Crossing out.** X crosses out the number the Nommer stands on, like a flag in minesweeper, and X again clears the cross; it does nothing on an empty cell, on a proven mark, or outside play. A crossed-out number cannot be eaten: Space does nothing there, with no sound and no life lost. Crossing out scores nothing and costs nothing. A guess draws a small grey X in the cell's sprite space and a proven mark a red one; either way the label is dimmed to grey, and sprites draw over the X. A Scrambler that replaces a number clears its cross, either kind, and clearing a level clears them all. Crosses do not affect hints: a crossed-out right answer can still catch the Nommer's eye.

Example explanations:

- 15 is not a multiple of 4: 4×3 = 12 and 4×4 = 16.
- 20 is not a factor of 36: 36 ÷ 20 = 1 remainder 16.
- 1 is not prime: a prime has exactly two factors, 1 and itself.
- 9 is not prime: 9 = 3×3.
- 8+5 = 13, not 12.
- (2+4)×4 = 24, not 20.
- ½ of 12 = 6, not 24. Half of 12 is 6; doubling it gives 24.
- In Mixed: ÷36 badge: 21 is not a factor of 36: 36 ÷ 21 = 1 remainder 15.

**Levels and lives.** Clearing a level scores a bonus of 25 × level. Every third level ends with a short intermission. Start with 3 lives, earn one more every 1,000 points, hold at most 6.

**Hints.** On by default ("Hints" in Settings, `hints` in the config file). While playing, when a correct cell lies within 3 moves of the Nommer (moves along the shortest path round walls; its own cell counts as 0) and the Nommer has stood still for a random 2–5 s, its eyes look toward the nearest such cell: left, right, up or down, along the axis where the cell is farther, sideways on a true diagonal, and down at a correct cell it stands on. A right answer in the next cell but behind a wall, with a long way round, is out of reach; the eyes still look straight at a cell in reach, through any wall. On a tie the eyes keep their current cell if it is still among the nearest, else take the first in reading order. Any move, even one blocked by the edge or a wall, and any eat make it look ahead again and restart the wait with a new random length; the wait freezes outside play. If the cell it looks at is eaten or scrambled, it looks at the next nearest, or ahead if none is in reach. The wait is drawn from a random stream of its own, seeded from the game seed, so hints never change the boards or the Snarks. The radius and the wait's range are in `nomnum-tuning`.

## Snarks

Snarks enter from the board's edges; one touch costs a life. A new type joins at each of the first four levels. From level 6 a Snark may also carry extra abilities, shown as a badge (sooner on Hard and Extra hard), and on Hard and Extra hard from level 7 a harmless fifth kind, the Reviver, floats in now and then to bring an eaten number back. On Extra hard a wrong answer can hatch into a Snark (see Difficulty).

| Snark | Colour | Behaviour | First level |
|---|---|---|---|
| Drifter | red | Enters and goes straight; at the board's edge it leaves. At a wall it turns right if that way is open, else left, else back the way it came, then goes straight again. 12 steps after its first turn (`snarks.drifter_wall_steps`) it exits by the nearest edge | 1 |
| Hopper | magenta | Hops at random through open sides for about 10 moves, then exits by the nearest edge | 2 |
| Stalker | yellow | Steps toward the Nommer 80% of the time, along a shortest path round the walls; moves at 1.4× the base step interval so it can be outrun | 3 |
| Scrambler | cyan | Wanders at random through open sides and replaces each number it leaves with a new one (new value drawn by the board generator for the current rule) | 4 |

**Walls and Snarks.** No Snark steps through a wall. A turn that would take a Drifter off the board counts as closed, so it turns into the board; straight ahead off the board it leaves as it always did, so on a board with no walls a Drifter crosses in a straight line however wide the board is. Its step count starts only at its first turn, which stops a Drifter that walls have turned into a loop from circling for ever. A Stalker's step is the first of a shortest path to the Nommer round the walls; of two such steps it takes the one along the axis where the Nommer is farther, either on a tie, as it chased before walls. Leaving by the nearest edge follows a shortest way off the board round the walls, toward the nearest side when there is a choice. On a board with no walls every Snark moves exactly as it did before walls.

**Extra abilities.** Each kind keeps its name, body, colour and own way of moving; an extra ability is layered on top and shows as a badge. A Snark draws its extras as it steps in, from the stage for the level of its difficulty's ability table (`abilities.normal`, `abilities.hard` and `abilities.extra_hard` in `nomnum-tuning`, which the game passes to `Tuning::ability_stage` through `abilities.table(difficulty)`):

| Badge | Ability | What it does |
|---|---|---|
| `^` | Jumper | Now and then (each step, chance 0.25, `abilities.jump_chance`) it crouches: it stands still for one step in its crouch frame, low and squat. On the next step it leaps two cells straight on, the way it last moved, over the cell between and any wall. It crouches only when that leap lands on the board and on no other Snark; if a Snark moves onto the landing cell during the crouch, the leap is called off and it takes an ordinary or extra step instead (its kind's own way, or a chase or wander step). A leap catches the Nommer on the cell it lands on and on the cell it jumps over, whichever of the two moves first |
| `!` | Chaser | Half its steps (`abilities.chase_chance` 0.5) go toward the Nommer along a shortest path round the walls, as a Stalker's do, instead of its own way |
| `~` | Scrambling | Changes the number of each cell it leaves, as a Scrambler does |
| `?` | Wanderer | 40% of its steps (`abilities.wander_chance`) are a random open move, as a Hopper's are, instead of its own way |

A kind never gets its own way as an extra: no `!` Stalker, no `~` Scrambler, and no `?` Hopper or Scrambler, whose steps are random open moves already. A Drifter can carry any of the four; a chase or wander step turns it, and it goes straight on that way. A crouch does not count against the steps a Snark has before it leaves; a leap, a chase step and a wander step count one each, and on its way off the board a Snark uses no extra.

Normal:

| From level | Chance a Snark may draw extras | Extras it may draw | Most per Snark |
|---|---|---|---|
| 1 | none | | |
| 6 | 30% | `?` | 1 |
| 7 | 40% | `?` `~` | 1 |
| 8 | 50% | `?` `~` `!` | 1 |
| 9 | 50% | all four | 1 |
| 11 | 60% | all four | 2 |
| 14 | 75% | all four | 2 |

Hard brings each step two levels sooner and a little more often, and three extras from level 12; Extra hard starts at level 3 and gives two extras from level 6:

| Hard, from level | Chance | Extras | Most | | Extra hard, from level | Chance | Extras | Most |
|---|---|---|---|---|---|---|---|---|
| 1 | none | | | | 1 | none | | |
| 4 | 30% | `?` | 1 | | 3 | 35% | `?` | 1 |
| 5 | 40% | `?` `~` | 1 | | 4 | 50% | `?` `~` | 1 |
| 6 | 50% | `?` `~` `!` | 1 | | 5 | 60% | `?` `~` `!` | 1 |
| 7 | 60% | all four | 1 | | 6 | 70% | all four | 2 |
| 9 | 70% | all four | 2 | | 8 | 80% | all four | 2 |
| 12 | 85% | all four | 3 | | 10 | 90% | all four | 3 |

The chance is of a draw, and the draw gives nothing when the stage offers no extra the Snark's kind can take: at level 6 only `?` is offered, so Hoppers and Scramblers (which never take it) get none, and at level 7 Scramblers, who take neither `?` nor `~`, get none. So the share of Snarks with extras is lower than the chance on those levels.

A test holds each table to at least the chance, the extras and the most of the one below it at every level. `Tuning::validate` refuses, in each of the three tables and naming it, a table that does not start at level 1 or whose levels do not rise, a chance outside 0–1, a stage with a chance but no abilities, an ability listed twice, and a "most" outside 1–4.

**Badges.** A Snark with extras shows only its most dangerous: `^` over `!` over `~` over `?`; with none it shows no badge. The badge is one bold glyph, black on the Snark's own colour, on the terminal cell at the top right of its sprite: column 7 and row 0 of the grid cell it rests in, clear of a Mixed badge and of the label row, one row lower while it crouches (a crouch leaves the top rows empty), and following the sprite between cells. A Snark part way off the board keeps its badge on the nearest cell of it still on the board. The badge is text over the packed pixels, so it reads the same with smooth edges on or off. A Snark caught by an extra says what its badge means: "A Hopper with ^ got you! Snarks with ^ crouch, then leap two cells, even over a wall."

**The Reviver.** On Hard and Extra hard only (`reviver.from_difficulty`; never on Normal), from level 7 (`reviver.from_level`), a random 15–25 s apart (`reviver.gap_secs`), the Reviver comes if the board has a ghost and none is flying. It is not bound to the grid: it starts at a random point one cell off the board and floats in a straight line, 1.5 cells a second (`reviver.cells_per_sec`), over cells and walls, to the ghost nearest that point (the first in reading order on a tie). There it restores that one ghost as the live right answer it was, so the count of cells left to eat rises by one, then turns to a random direction and floats off the board and is gone. It is harmless: it never touches the Nommer, nor the Nommer it, and it counts toward no limit on the other Snarks, since it never takes a cell and the cap is about how many can catch the Nommer. A caught Nommer sends the Snarks off; the Reviver floats on. A cleared level takes it away with the ghosts. It draws by inversion: each pixel of its ghost-shaped sprite takes the opposite of the colour under it from a fixed table (the base palette entry nearest the colour's RGB complement, the same in every scheme: the deep blue board goes light grey, grid lines orange, walls brown, the Nommer's green purple), so its hollow eyes and ragged hem show the board through; a label or Mixed badge under it swaps its text and background colours. It always wears a `↺` badge, black on white, placed as a Snark's.

**Random streams.** Extras, every Jumper, Chaser and Wanderer choice, the values a `~` Snark leaves, everything the Reviver does and every hatch (its clock, the kind, its heading and its extras) draw from the Snark stream, and only on levels and difficulties where the tuning puts them, so a Normal game below level 6 plays exactly as before. A Scrambler's own values still come from the board stream; a `~` extra's come from the Snark stream, so an extra never shifts the boards of later levels.

**Glyphs.** `^ ! ~ ?` are ASCII. `↺` (U+21BA) is one column wide and East Asian Width neutral, not ambiguous like the arrows U+2190–2199, so it stays one column even in a terminal set to the CJK convention; it is not in Unicode's `Emoji` set. A test holds all five to that.

**Entry warning.** A flashing marker shows at the board edge by the entry cell 1.5 s before a Snark steps in. A Snark is never queued to enter at the Nommer's cell.

**Collision.** A Snark stepping onto the Nommer, or the Nommer walking into a Snark, costs a life. A Jumper's leap counts as passing through the cell it jumps over: it catches the Nommer standing on that cell or on its landing cell, and the Nommer stepping into the cell a Jumper has just leapt over is caught too, whichever moves first in the frame. All Snarks then leave the board and the spawn timer restarts.

**Snark pressure** (`difficulty` in `nomnum-tuning`, the same on every difficulty setting), with level L:

- Most Snarks on the board at once: min(1 + ⌊L/2⌋, 5)
- Seconds between spawns: max(2.5, 8 − 0.6L), ±20% jitter
- Seconds per Snark step: max(0.35, 1.1 − 0.07L)

## Difficulty

A setting with three values, Normal (the default), Hard and Extra hard ("Difficulty" in Settings, the first row; `difficulty = "normal" | "hard" | "extra_hard"` in the config file, where a missing or unknown value reads as Normal). It is read when a game starts, and the mode screen shows it under its title ("Difficulty: Hard") so it is plain before a game begins. With the row selected, Settings says in a line what the choice changes. The game holds it as `GameConfig::difficulty` (`Challenge` in `nomnum-tuning`); the boards, the walls, the rules and the Snark pressure are the same on all three.

| | Normal | Hard | Extra hard |
|---|---|---|---|
| Snark extras | from level 6 | from level 4, more often | from level 3, more often still |
| The Reviver | never | from level 7 | from level 7 |
| Wrong answers hatch | no | no | yes |

**Hatching** (Extra hard, `hatching.from_difficulty`). A wrong eat costs a life and shows its box as on any difficulty, and also arms the cell: the wrong number stays, drawn as any wrong number is (crossed out through level 5, as it was), and a clock is drawn for it from 2–10 s (`hatching.secs`). The clock starts the first moment the Nommer is off the cell, and from then on runs wherever the Nommer goes, back onto the cell included; like every clock it holds still while play is paused or a box is up. Eating an armed number again costs another life and leaves its clock as it was. From 1.5 s (`hatching.wobble_secs`) before its time, the label wobbles: it shakes one terminal column left, back, right and back three times a second (a pixel column is half a terminal column, and a label is text, so a column is the least it can move), and while it is off centre it flashes bold yellow. A label with no column to spare, nine characters wide, flashes in place; one eight characters wide has room only on its right, so it shakes right and back, and flashes in place on the other beats. When its time is up the number is gone, leaving no ghost, and a Snark of a kind the level has (drawn evenly) stands on the cell, facing a random way, with the extras its difficulty's table deals at the level; it waits a step's time, then moves as its kind does, and the hatch chirps like an entry warning. It never hatches onto the Nommer: while the Nommer stands on the cell, or is moving into it, the hatch waits, still wobbling, and comes the moment it steps off. It waits the same way while a Snark stands on the cell, while an entry warning is pending on it, or while the board holds as many Snarks as the level allows (`max_snarks`, Snarks waiting to enter included). Each due hatch that can go goes, oldest first: one that is blocked waits and does not hold up the ones armed after it, so when only one place is left a later hatch can take it. A hatched Snark is not the level's newcomer: the first Snark of a kind's first level still comes in from the edge. A Scrambler, or a `~` Snark, that rewrites an armed number takes the wrong number away and disarms the cell. Clearing a level cancels every pending hatch. A catch keeps them: the Snarks leave but the wrong numbers stay, so each armed cell keeps its clock and hatches once play goes on; a catch should not wipe away the trouble a wrong answer made.

**Scores.** Each high score records the difficulty it was played on (`difficulty` in `scores.json`; a line from before, or with a value this version does not know, reads as Normal, and the rest of its table still loads). Each mode keeps one top ten across all three, and the table shows each line's difficulty in a column of its own, so a Hard score is never read as a Normal one.

## Graphics

The board is drawn as a pixel image and packed into terminal cells with sextant glyphs (U+1FB00–U+1FB3B; each cell is 2×3 pixels). The sextant set lacks the empty, full, left-half and right-half patterns; use space, █, ▌ and ▐ for those. No fallback glyph set: a startup check shows a test pattern so the player can tell at once whether their font draws sextants.

**Two-colour cell packer.** Per frame:

1. Draw the scene into an indexed-colour framebuffer at sub-cell resolution: grid lines, cell backgrounds, sprites.
2. For each terminal cell, read its 6 pixels, pick the two most common colours, snap every pixel to the nearer of the two.
3. Turn the on/off pattern into a glyph, first colour as foreground, second as background.

A cell holding three or more colours loses detail; sprites keep at most two colours per cell where it counts (eyes, mouth). The board colour under a sprite is the second colour, so sprites blend in with no box.

**Menu wallpaper.** The title and the menu screens (mode select, how to play, high scores, settings) draw a faint wallpaper of large pixel math symbols (`+ − × ÷ = √ π %` and digits) in two very dark greys, from a fixed seed so a given window size always looks the same. Symbols keep clear of every block of text, every menu choice in any selected state, and the logo, so text always sits on plain black. The play screen and the startup check have none, and 16-colour terminals skip it because their greys are too bright.

**Board borders.** When the window has room, a Normal board gets a decorative border: from 88×30 for the 6×5 board, which is the play screen's own room (the board plus 10 columns a side, and 2 rows above and below) plus 4 columns a side and 3 rows above and below. Below that, and always with the Large board, there is none and the screen is exactly as at 80×24. The border is a ring round the board: a gap of plain screen (1 row, 2 columns), then a strip 2 rows tall along the top and bottom and 4 columns wide down the sides, which look about as thick as each other since a cell is twice as tall as it is wide. The status and rule lines sit above the ring and the message and key lines below it, so they span the border's width; nothing of the border touches the board or a line of text. The window's size is read each frame, so a window grown during play gains a border at the next frame and loses it if it shrinks back.

Each level draws one of eight motifs: vines, flowers, pipes, tetrominoes, bats, trees, stained glass and rocks. A game deals them in an order of its own, shuffled from the game seed by a hash that draws from none of the game's random streams (so the determinism digests do not move), and the levels go through that order round and round: every motif shows within eight levels and consecutive levels never repeat one. The motif is chosen apart from the board scheme, whose colours it takes: the scheme's board and grid-line colours and two more palette inks per scheme, a light tint of the grid lines and an accent (gold on the deep blue, turquoise on rust, coral on sea teal, gold on plum, rose on moss, honey on maroon). In 256 colours they are the nearest xterm colours; the green screen has one middle and one bright green for them (Green and LightGreen in 16 colours), and 16 colours in colour use cyan and light yellow. White appears now and then: the bats' moons, the jewels in the stained-glass corners.

A motif is text art in `gfx/border/motifs.rs`, each piece in two layers: pixels, two to a cell across and three down, packed by the same two-colour packer as the board; and glyphs, one character to a cell, drawn in their own colour over whatever the pixels leave under them (a florette on the screen's black, a bolt on a pipe coupling). A motif has a top strip, a side strip, a corner and, if it likes, a medallion for the middle of the top and bottom edges. The bottom is the top upside down, the right side the left in a mirror and the other corners the top-left's mirror images, unless the motif draws its own: trees and flowers stand upright on every edge. A pixel-only motif may leave out its side strip, and the top strip is turned on its side for it (stained glass, which needs a tile a multiple of three cells long so it makes whole rows). A strip is a tile a few repeats long, laid from the middle of its edge toward the corners: in a symmetric motif the half before the middle is the mirror image of the half after it; a pipe or a wall of pieces runs on unbroken. At the corners a continuous motif is cut wherever the edge ends, and a motif of separate things (bats, trees) leaves out a tile it would cut short.

Glyphs must be one column wide everywhere and never an emoji, or they shift every column after them. A test holds every glyph a motif uses to a vetted list (`❦ ✿ ❀ ❁ ✦ ✧ ◉` and heavy box drawing `━ ┃ ┏ ┓ ┗ ┛ ┳ ┻ ┣ ┫`), each `unicode-width` 1 and outside Unicode's `Emoji` set, which a terminal may draw as a two-column colour emoji after a VS16 or by its font's choice. That rules out, among others, ☘ ♣ ♠ ♦ ⚜ ❇ ☀. The box-drawing glyphs and `◉` are East Asian ambiguous width, one column in every terminal not set to the CJK convention.

Motifs with smooth shapes (bats, rocks, stained glass) follow the "Smooth edges" setting the way the test pattern does: their pixels are hinted for automatic smoothing, against the screen or, for stained glass, against its own dark leading, which stands in for the screen round the strip so a pane's edge at the rim still smooths. Blocky motifs (pieces, pipes, vines, flowers, trees) stay square.

**Shadows.** Every popup, and the board, casts a drop shadow (`ui/shadow.rs`): an L-shaped strip one row below and two columns right of the box, whose cells keep their glyphs but have their colours cut to about 40% (rgb scaled exactly, a 256-colour index replaced by the nearest darker one; in 16 colours the background goes black and the foreground dark grey; on the green screen light green becomes green and green black). The box is drawn after its shadow, so it covers its own corner. The board's shadow is cast after the border and before the board; with a border it falls exactly into the gap of plain screen between board and ring, so it darkens none of the border's art. It is never cast over a line of text: the status, rule, message and key rows are kept clear across the whole width. At 80×24 the row under the board is the message line, so the strip below is dropped and only the strip beside the board remains. A popup's shadow, cast later, darkens over the board's. The offset is whole cells, not the board's half-cell sextant pixels. The play screen sits on a very dark backdrop so the shadows have something to darken (see Layout); in 16 colours the backdrop is black, so the board's shadow does not show there.

**Smooth edges.** An optional last step of the packer, on by default ("Smooth edges" in Settings, `smooth` in the config file). Where a diagonal edge crosses a cell, the cell can use a smooth mosaic glyph (U+1FB3C–U+1FB67) instead of a sextant. Each of those splits the cell along one straight line between points of its 2×3 lattice and is still two colours, so the swap happens only in a cell whose two colours are exactly the two sides of the edge; a three-colour cell keeps its sextant. The framebuffer keeps a per-pixel hint that says where to try. Sprite art marks outline pixels with `/` (an edge rising to the right) or `\` (falling); a marked cell takes the mosaic that best matches its own pixels and runs the marked way. Sprites use their marks only while at rest, so a moving sprite draws plain sextants and its edges do not flicker. The test pattern is hinted for automatic detection instead: a cell gets a mosaic only when the line, extended, agrees with the pixels around the cell, as it does along a staircase that continues across the cell; a lone notch such as an eye keeps its sextant. The title logo is never smoothed: its N and M diagonals came out uneven with mosaics. With the setting off the output is byte for byte the plain sextant renderer's. The test pattern then also shows a short row of mosaics, so a terminal that draws sextants but not mosaics shows that too.

**Layout.** At 80×24 the board is 6×5 grid cells, 60 columns × 20 rows. Each grid cell is 10 × 4 terminal cells (20 × 12 sextant pixels). Grid lines are 1-pixel lines in the framebuffer, not box-drawing characters. A wall is its grid line thickened to 2 pixels into the next cell (`scene::WALL_PX`) in the wall colour, running on over the crossings at both ends so walls that meet join: a wall between cells side by side fills the right-hand cell's first terminal column, which labels always leave clear, and a wall between cells one above the other fills the top two pixel rows of the lower cell's first terminal row, in its sprite space, above every label. Sprites draw over walls. In each grid cell the top 3 rows are pixel space for sprites and the bottom row is the number or expression as crisp text. On a Mixed board a cell's badge sits at the top of its right margin, terminal columns 8 and 9 of rows 1 and 2: the sign on the first row and the number, at most two digits, under it, as bold text, or for primes a P drawn in pixels across both rows, the same with "Smooth edges" on or off. (A diamond gem was tried first: smoothed it read well, but in plain sextants it came out as a plus sign, which no badge in a math game may look like.) That is the one place in a cell nothing else uses: the top row holds the grid line and any wall above the cell, which a character there would cut; column 0 holds the wall on its left; a resting sprite fills columns 2 to 7 of the top three rows; the label owns the bottom row. So a badge never covers a grid line, a wall, a label, a ghost or a cross, and the Nommer standing on a cell, in any frame and looking any way, leaves the badge whole. A sprite passing over a badge hides it where it covers, as it hides a label, and so does an entry warning flashing on the board's right edge. The whole play screen is filled with a backdrop, the menu wallpaper's darker shade (`Palette::backdrop`: `#131317` in truecolor, `#041308` on the green theme, and in 256 colours each theme's nearest xterm grey, black in 16 colours); the text rows keep their own foregrounds on it, the gap between board and border and the border's clear pixels show it, and popups clear their own box and cast their shadow over it. A status line above the board shows level, score and lives, plus the rule line; a message line sits below. With room for one, a border rings the board between it and those lines (see Board borders).

**Startup check.** At launch, measure the terminal and check that a board fits (6×5 needs 80×24). Each game then lays its board out for that launch size: the normal 6×5 grid (`board.normal_grid` in `nomnum-tuning`), centred, or with the Large setting as many grid cells as the space allows. Draw a sextant test pattern in the same screen, with a row of smooth mosaics when smooth edges are on. If it doesn't render, the player can exit and read a short note on getting a font and terminal that draw sextants (kitty, vtium, WezTerm, foot, or a font such as Iosevka / Cascadia that carries Legacy Computing).

**Resizing during play.** A low-frequency check re-reads the terminal size. Smaller than launch: pause and ask for the window to be restored. Larger: keep playing, show a notice. The board keeps its layout either way. The check compares against the launch size even when a Normal board would fit a smaller window, which keeps the rule simple.

**Sprites and motion.** Sprites are small bitmaps at sextant resolution, stored as text art in the source (`..##..` rows with a palette key). Nommer: idle plus two chomp frames. For hints, the art shows the eyes looking ahead and the code names each frame's eye whites; the four looks are made from that by moving the pupils one pixel inside the whites (sideways they slide to the side they look toward, down they sink behind the lower lid). The whites, the outline and its smoothing marks stay put, and the gaze shows only while the Nommer rests. While it walks, the Nommer grows little legs: two walk frames, swapped on each move, 3 pixels tall under its face, so at rest in a cell they reach into the label row and sprite pixels win over the label while they are out: mid-stride a short number still shows between the feet, and the other frame covers it. They stay out for a short linger after it stops (0.3 s, `timings.legs_linger_secs` in `nomnum-tuning`), then tuck away and the whole number shows again. A move during the linger keeps them out; eating leaves them alone; the linger freezes outside play. The Nommer counts as resting, for smoothing and the gaze, only once its legs are tucked, so the legs never need smoothing marks, and a resting Nommer draws exactly as it did before it had legs (the smoothed board golden was captured before). The title logo's Nommer has no legs: it chomps along a logo with no room under it. Each Snark: two walk frames, and a crouch frame for the beat before a Jumper's leap. The Reviver's sprite is a shape only: it inverts what it covers. Game logic stays on the grid; rendering interpolates sprites between cells over 100 ms for the Nommer and over each Snark's step time. Sprites cross label rows while moving; the pixels win for those frames. Render at 30 fps; ratatui only writes changed cells.

**Badge colours.** Each kind of badge has a colour of its own, the same on the board and in the rule line: `×n` yellow, `÷t` aqua, `=t` pink and the prime P orange. A test holds the text badges, in every scheme at every depth that shows schemes, to a contrast ratio of at least 4.5 with the board (4.0 on the green screen), and the P, which is pixels, to the sprites' colour difference.

**Colour.** Default palette: 16 colours in the spirit of 1980s home-computer low-res palettes. 24-bit colour when `COLORTERM` is `truecolor` or `24bit`, otherwise nearest of the 256 xterm colours, otherwise 16 ANSI colours. An optional green-screen theme draws everything in shades of phosphor green.

**Board schemes.** Each level recolours the board, the way old Atari games recoloured the playfield, so a new level feels new. A scheme sets the board, its grid lines, its ghost, a shade two thirds as bright as the board (`scene::GHOST`), and its walls, the grid lines' colour taken half way to white (`scene::WALL`). The ghost shade draws the faded label of a number the Nommer ate correctly (see Ghosts under Moving and eating), centred like a live label. In 16-colour mode the ghost shade is Black on the Blue board, so ghost labels show black on blue; they are invisible only on the 16-colour green screen, where the ghost and the board both map to Black. Walls in 16 colours are white on the blue board's light blue grid lines, and light green on the green screen. In 256 colours a wall is the xterm grid line's colour lightened, so a scheme that borrows another hue keeps its walls in that hue. The framebuffer always holds the same four palette indices for these roles and the palette, given the level's scheme, says what colour they are, so every scheme draws the same pixels and glyphs and only those four colours change. Sprites, warnings, crosses and labels keep their colours. Level 1 is scheme 0 and the levels then go through the schemes in a fixed rotation (`scheme::for_level`), so consecutive levels always differ; the change lands with the "Level N" intro, which already shows the new board behind it.

| # | Scheme | Board | Grid lines | 256 colours (board, grid) |
|---|---|---|---|---|
| 0 | deep blue | `#1C1E6A` | `#345ED8` | 17, 62 |
| 1 | rust | `#4E220C` | `#A0541E` | 52, 130 |
| 2 | sea teal | `#004030` | `#1A8466` | 17, 30 |
| 3 | plum | `#46185A` | `#8A48B8` | 53, 97 |
| 4 | moss | `#263A0A` | `#5E8E22` | 54, 98 |
| 5 | maroon | `#501428` | `#A0384E` | 52, 131 |

Scheme 0 is the original deep blue, byte for byte. Every board is dark and saturated. A second test holds every scheme's walls, at every depth that shows schemes, at least ΔE 40 from the board and 20 from the grid lines (30 and 15 on the green screen) and brighter than the grid lines, so a wall never passes for one more grid line. A test holds each scheme to a readability rule at every depth that shows it: the CIE76 colour difference (ΔE) between the board and each sprite and marker colour (the Nommer, the four Snarks and their warnings, eye whites, black pupils and mouths, red eyes, both crosses) is at least 30, labels keep a contrast ratio of at least 7 and dimmed labels at least 4.5. The black pupils and the grey X rule out a charcoal board, and xterm's dark cube rules out several hues in 256 colours: there rust and maroon share xterm's dark red, sea teal borrows the blue board with teal grid lines and moss borrows violet, and the next level still always differs. The green-screen theme steps the board's brightness instead of its hue: scheme k shows green level k mod 3, the original green board and two darker ones, held to a looser rule (ΔE 20, dimmed labels 4.0) because one hue leaves only brightness to differ, and the original green board measures just above those. Sixteen colours have no dark colours to choose from and the green screen in 256 colours no dark greens, so both keep scheme 0 for every level.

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

Single binary, in a Cargo workspace with two library crates beside it: `nomnum-tuning` holds the numbers and `nomnum-builders` makes the problems. Input and game logic share the main thread with the renderer; sound runs on cpal's callback thread and only reads from the queue.

**Where the numbers live.** Every game-rule number is in the `nomnum-tuning` crate (`crates/nomnum-tuning`): scoring, lives, board generation, each mode's ranges, each Snark kind's behaviour, the difficulty curves, the phase timings, the Hurry threshold and the level recipes that say which builders make each level's cells. `Tuning::default()` is the game as this document describes it. The formulas that combine those numbers with the level, such as `max_snarks(level)` and `spawn_gap(level)`, are methods on `Tuning`, beside their numbers. The game holds the `Tuning` it was started with (`GameConfig::tuning`) and reads every rule number from it, so `game/` keeps only the logic. Maze walls live in `game/walls.rs`: the set of walled edges, `blocked` and `open` for a step, and the breadth-first searches that the Stalker's chase, the way off the board, the hint reach and the connectivity check share. Rendering, palette, sound and layout numbers are not game rules and stay with their code. A test plays seeded games with scripted input (the Seek and Dodge players of `game/bot.rs`, which share the bot's path step and move exactly as they did before the bot) and compares a digest of the whole state against recorded values; a second, board-blind digest leaves out the rule and the cells, so a change to how cells are dealt can show that the Snarks, the Nommer and the score did not move. Walls steer every move, so both digests see them: when walls arrived every recorded game that starts past level 1 changed, the Multiples level 1 game kept its digest, and with the walls tuned away all of them came out as before. The digest also sees each cell's badge and every rule on the board; when Mixed boards took badges only the Mixed game's digest moved, and every board-blind digest, the Mixed one included, held. Each digest line ends with the Reviver while one flies, and a Snark's extras and crouch only when it has them, so a game that meets neither hashes as before: when Snark abilities arrived only the games that reach level 6 moved (the Equals, Primes level 5 and Factors games, and the board-blind Factors and Equals games), and with the ability table cut to its first stage and the Reviver tuned past every level played all of them came out as before. The recorded games are on Normal unless they say otherwise. When the difficulty setting came and the Reviver left Normal, the two Normal games that reach level 7, Equals and Factors (and the board-blind Factors game), moved, since the Reviver's clock no longer draws from the Snark stream there; with the Reviver tuned back onto Normal all of them came out as before. A Hard game (the Factors game again, which with Normal's ability table hashes as the Normal one did before) and an Extra hard game whose wrong eat hatches were added then; each digest line ends with the armed cells while there are any, so a game with none hashes as before. The Reviver's position goes into the line to three decimals, so the last bit of a platform's libm cannot move a digest; the Hard game was recorded again once, for that and for the Jumper's leap catching the Nommer on the cell it jumps over, and the Normal game, which has no Reviver, held.

**Where the problems come from.** The `nomnum-builders` crate (`crates/nomnum-builders`) is pure code with no terminal or game state. It owns the rule (`Rule`: title, what fits, why a value misses), the cell value (`Value`, a bare number or an `Expr`), the expression tree with its one evaluator and one formatter, the builders, and the `Dealer` that fills a board from a level's recipe. The game asks the dealer for each cell and keeps the grid, the marks and the play.

**Main loop.** Poll input until the next tick. Advance the game in fixed 1/60 s steps. Render at 30 fps.

| Module | Owns |
|---|---|
| `crates/nomnum-tuning` | every game-rule number, the level recipes, the kinds Mixed deals by level, and the formulas over them, in one `Tuning` struct (serde-ready, each field documented in its unit) |
| `crates/nomnum-builders` | rules, cell values, expressions, the problem builders and the dealer; property tests over many seeds, targets and levels |
| `game/` | rule choice per level, the board grid, Nommer, Snarks, scoring, phases. Pure logic, no terminal or audio code; reads its numbers from `Tuning` and its cells from the builders. |
| `gfx/` | framebuffer, cell packer, sprites, palette, board widget, rule badges, board borders and their motif art, sextant test, title logo |
| `audio/` | oscillators, effect sequencer, cpal output, device list, WAV dump |
| `ui/` | screens, status line, key mapping |
| `game/bot.rs` | the computer player of demo games and `--autoplay`, and the scripted players of the determinism tests |
| `app.rs` | main loop, screen state machine, resize check |
| `app/attract.rs` | the idle timer, the demo games and `--autoplay` |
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

Files (XDG): `~/.config/nomnum/config.toml` with `difficulty = "normal" | "hard" | "extra_hard"`, `color = "auto" | "truecolor" | "256" | "16"`, `theme = "color" | "green"`, `volume = 0.0–1.0`, `music = true|false`, `sfx = true|false`, `smooth = true|false`, `hints = true|false`, `board = "normal" | "large"`, `audio_device = "<name>"`; `~/.local/share/nomnum/scores.json`, top 10 per mode with name, score, level, difficulty, date.

Flags: `--mode`, `--level`, `--seed` (repeatable boards), `--mute`, `--autoplay`, `--dump-sfx <dir>`.

## Attract mode and autoplay

**Attract mode.** After 30 s without a key press (`demo.idle_secs` in `nomnum-tuning`) on the title or a menu screen (mode select, settings, high scores, how to play), the computer starts a demo game. Play, pause, the name entry at game over and the quit question never start one, and neither does the startup check, nor a window smaller than the game's (the size the startup check passed at) or the menus' own. The play screen looks as in a game, at 80×24 as everywhere, except that its key line, the last line, shows `DEMO · press any key` instead of the keys. Any key press ends the demo and goes back to exactly the screen it came from, with the same choice selected; that key does nothing else, so it cannot change a setting or open a menu. Only a key press does it: a resize, a focus change or a key's release does not. (Ctrl+C still quits.) Terminals without key releases send a held key as repeated presses, so key presses are ignored for 0.15 s (`demo.key_quiet_secs`) after a demo ends, and a held key does not go on to move the menu. A demo also ends by itself after 90 s of game time (`demo.time_limit_secs`), or 3 s after its game is over (`demo.game_over_secs`), with the game-over box showing for those seconds; either way it goes back to its screen, and the idle timer starts again from then. Each demo is the next mode in menu order (Multiples, Factors, Primes, Equals, Mixed, then round again), starting at the next of `demo.levels` (3, 6, 2, 5: four levels against five modes, so every pairing comes up in twenty demos), always on Normal whatever the difficulty setting, on the board size set, from a fresh seed. So the demos show walls, Mixed badges, Snarks and, at level 6, Snark extras.

The demo's sound effects are off. Its music is the game's own, as the director plays any game: the title tune stops when the demo starts, each level plays its tunes and ambience, the explanation box has its cue, and the menu's title tune comes back with the menu. The status line's sound note says what the settings say, since the demo changes none of them.

**`--autoplay`.** Starts the computer playing at launch, with the sound as set. When the window is big enough for a board it skips the startup check and uses the saved sound choice; otherwise the startup check shows first and play starts once it passes. It plays level after level, and 3 s after a game over starts a new one: `--mode`, or each mode in turn; from `--level`, or level 1; on the difficulty set; with `--seed` for the first game and the next seed for each one after (so a run repeats), or a fresh seed each game. The key line shows `AUTOPLAY · press any key`. While the computer plays, the animation (blinks, flashes, wobbles) is timed by game steps, not the clock, and `--autoplay` draws once per two steps (30 frames a second), so with `--seed` and the same terminal size every run draws the same frames; a stall delays frames and does not change them. A key press goes to the title screen, swallowed as in a demo, and the app goes on as usual from there, attract mode included.

Neither a demo nor `--autoplay` ever records a score or asks for a name, and neither changes the config, apart from the startup check, which saves the sound choice as always: every key that could is swallowed.

**The bot.** The computer player is `game::Bot`. The app asks it for an action each game step, before the tick. It plays like a decent player, not a perfect one:

- It takes a step every 0.25–0.4 s (`demo.step_secs`, drawn afresh each step).
- It heads for the nearest right answer by a shortest path round the walls, across before down where two paths tie. It knows which cells are right: it is a demo, not a student.
- A cell within one move of a Snark, or of a cell a Snark is about to enter by (`demo.dodge_radius`, counted in straight moves, walls aside), counts as near one. At 90% of its steps (`demo.dodge_chance`) it keeps clear of them: standing near one, it steps to the open neighbour farthest from every Snark; heading for an answer, it takes no step onto a near cell, and waits for the Snark to pass when every way on is near one. It never steps onto a Snark's cell when it has another way.
- On a right answer it stops a while first a quarter of the time (`demo.linger_chance`, for 0.4–1.2 s, `demo.linger_secs`), else eats at its next step.
- On each wrong number it steps onto it eats it 2% of the time (`demo.wrong_eat_chance`), so now and then the explanation shows: about one wrong eat to 25 right ones.
- It reads a box for 2 s (`demo.read_secs`) before it closes it: the level intro, an explanation, the intermission, a pause.
- After 4 steps in a row without a move or an eat (`demo.stuck_steps`) it moves anyway, to a random open neighbour that holds no Snark, so it never stands still for long; with no right answer it can reach it wanders the same way.

The bot draws from a random stream of its own, the game seed XOR a constant, so a seed replays the same demo, and it never shifts the game's own streams. `Tuning::validate` refuses a `demo` section with an idle time or time limit not above 0, a negative game-over or read time, no levels or a level outside 1–99, a step range not above 0 or the wrong way round, a linger range below 0 or the wrong way round, a chance outside 0–1, `stuck_steps` 0, a `dodge_radius` above 10, or a negative `key_quiet_secs`.

## Testing

- Unit tests for each rule mode and board generation, including the minimum correct-cell count, distinct right answers on bare-number boards, and the pattern-table share.
- Property tests in `nomnum-builders` over many seeds, targets and levels: every right label is worth its target, no wrong one is, every label fits 9 columns, every step is whole and not negative, each builder writes each of its forms, and the recipes are sound. `cargo test sample_boards -- --ignored --nocapture` prints sample boards to look over.
- Packer tests: known pixel patterns map to the expected glyph and colours.
- Mixed tests: each cell fits its own badge, of every kind, and its explanation follows its badge; boards share their cells between their kinds with right and wrong cells of each; the kinds per level follow the tuning; badge numbers keep to two digits; the legend for two, three and four kinds fits an 80-column screen. Badge rendering: each badge in its place and colour, smooth edges on and off; no pixel outside the prime P changes, and no text badge lands on a grid line, wall, label or cross; every resting sprite, frame and gaze leaves the badge whole; a passing sprite hides it; a crossed-out cell dims it; a ghost has none.
- Screen snapshots with ratatui's `TestBackend`, fixed seed.
- Attract tests, driven through the app as the main loop drives it: the idle timer starts a demo on every menu screen and never in play, at startup or over a question; any key goes back to the same screen and selection and does nothing there; a resize, a focus change or a key's release does not end it, and a window smaller than the game's starts no demo; a window grown since launch shows no notice in a demo; a key ignored just after a demo; two `--autoplay --seed` apps draw the same frames; a demo plays no effects (checked on the effects the app would play), never records a score or asks for a name, and ends at its time limit and after its game over; demos go through the modes and levels on Normal; `--autoplay` parses, starts playing with `--mode`, `--level` and `--seed`, waits for the startup check in a small window, starts the next game after a game over, and goes to the title on a key; the banner takes the key line and nothing else.
- Bot tests: a step no faster than the shortest step and never more than 3 s still in play; it clears walled levels of every mode; it is caught at most half as often as the same bot that never dodges, and fewer than one move in ten lands next to a Snark; it slips now and then but rarely; it sometimes stops before eating; it reads a box for its read time and then closes it, and carries on after a pause; it is deterministic per seed. The determinism digests did not move when the scripted players moved into `game/bot.rs`.
- Difficulty tests: the setting round-trips through the config and an old or unknown value reads as Normal; each difficulty deals extras from its own table, and the harder tables give at least as much at every level; the Reviver never comes on Normal and comes on Hard and up; hatching arms a cell only on Extra hard, starts its clock only once the Nommer leaves, wobbles from 1.5 s before, hatches a Snark of a kind the level has, waits while the Nommer stands on the cell and while the board is full, is cancelled by a level clear and kept through a catch, and leaves the board stream alone; scores carry their difficulty and old files load.
- Border tests: every glyph vetted, one column and never an emoji; every piece the size its place needs and at most two colours a cell; edges of every length laid out and cut as described; corners in the four corners; the border drawn only in its strips; none below 88×30 or round a Large board, and never over the board or a line of text. `NOMNUM_PREVIEW_DIR=dir cargo test gfx::border::tests::contact_sheet -- --ignored` writes contact sheets of every motif in every scheme, and in 256 colours, green and 16 colours, as ANSI text; `tools/ansi2png.py` turns each into a PNG.
- Audio checked by ear from `--dump-sfx` WAVs; unit tests for sequence lengths and no NaN/clipping.
