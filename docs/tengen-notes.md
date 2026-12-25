# NES Tengen Tetris: mechanics read from the cartridge code (2026-12-22)

Source: the owner's own cartridge dump (not included) (iNES, mapper 3 CNROM, 32 KB PRG at $8000,
reset $A911). Disassembled with `tools/dis6502.py <rom> START END` / `xref ADDR`. Only facts (numbers, rules) are
used in Fourtris; no code, graphics or sound from the cart. The ROM is not in this repo.

## RAM (per player, X = 0/1)
`$60,X` row (spawn 4), `$62,X` column, `$64,X` piece (1..7, 0 = none), `$66,X` next, `$68,X` rotation 0..3,
`$6A,X` frames left on this row, `$42,X` held buttons, `$46,X` new presses, `$3E,X` last frame's held buttons,
`$01AA/$01AC,X` left/right repeat counters, `$01AE/$01B0,X` B/A repeat counters, `$01B2,X` soft-drop counter,
`$01B4,X` soft-drop delay, `$01CE,X` line-clear timer, `$042C/$042D` level as two ASCII digits, `$2F` bit 7 = co-op.
Buttons (read from $4016 by $A400): A=$01, B=$02, Select=$04, Start=$08, Up=$10, Down=$20, Left=$40, Right=$80.

## Findings
- **Gravity** `$9AEE`: table `$9B36` = 33 28 24 20 17 14 11 9 7 6 5 5 4 4 3 4 3 3. Levels 10-15: if `(row & mask) == 0`
  use table[level] else table[level-1]; levels 16+: the other way round; masks `$9B5A` = 1 0 1 0 3 1 3 0 (levels 10-17).
  Gives 5.5 5 4.5 4 3.75 3.5 3.25 3 frames/row, alternating by row (not by frame). Co-op (`$2F` bit 7) uses `$9B48`
  = 33 28 24 20 18 17 16 15 14 13 12 11 10 9 8 7 6 5 at every level. After each reload the soft-drop delay is capped
  at the gravity value.
- **Sideways** `$8073`/`$8097`: Left held (Down not held): counter+1, at 11 -> move, counter = 5. Not held -> 0. A press
  moves at once. Blocked move -> counter = 9. New Left/Right presses are dropped if Down was held last frame (`$8064`).
  => moves on frames 0, 10, 16, 22, ...
- **Rotation** `$836B`: B = rotation index +1, A = index -1 (A clockwise). Blocked -> column-1, else undo. Held B/A
  repeats when its counter reaches 15, then restarts at 0 (`$80B9`, `$80D5`).
- **Soft drop** `$80F1`: only when (held & $E0) == Down. Counter+1; at >= delay: fall, delay-1 (not below 1), reload
  gravity, counter = 0. Not soft-dropping -> delay = 5. => 5,4,3,2,1,1,...
- **Spawn** `$9929`: row timer = 20 and soft delay = 20 (48 for the game's first piece); rotation 0, row 4, column
  `$99ED` = 7 (co-op `$99EB` = 3 / 9). Randomizer: RNG `$99EE` AND 7, reroll 0 => uniform 1..7.
- **Drop / lock** `$83B1`: row+1; partner piece in the way (`$8C15`, co-op) -> undo, timer = 1, soft delay = 5; stack in
  the way (`$8658`) -> undo and lock (no lock delay). After placing and scoring: row < 6 (top still in the 2 hidden
  rows) -> game over (`$83CE`).
- **Score** `$9A47`: r = level+1, product r*(r+h) via `$98D7`, h from the collision check `$8658` (row of the lowest
  blocking cell). Doubled with a 999 cap (`$9A17`) only if the soft delay is < 2 (full-speed soft drop).
- **Line clear**: timer `$01CE` = 29 frames ($1D), co-op 33 ($21); the player is frozen meanwhile, in co-op both (`$82D7`).
- **Sideways gravity bump** `$862E`: after a successful sideways move, +2 frames on the row timer of whichever player's
  piece is higher (compares `$60,X` with the other player's row even in versus). Not used in Fourtris.
- Shapes `$86C3`: 4x4 bitmaps per piece and rotation; match `game::cells()` (test `shapes_match_the_cartridge`).
