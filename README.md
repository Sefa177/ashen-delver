# Ashen Delver

**A tactical terminal roguelike set beneath a dying world.**

The old fires have gone out, but something still burns below. Descend through six shifting levels, outlast the creatures of the Veil, and face the Ashen Warden before the world above is lost.

## Features

- Procedurally generated dungeons made from connected rooms and corridors
- Turn-based movement and combat, with enemies that pursue, flank, and attack at range
- Four enemy types, including a final-floor boss
- Line-of-sight fog of war and persistent map exploration
- XP, escalating levels, stronger attacks, and health-restoring level-ups
- Limited healing flasks and a rechargeable area-damage Veil pulse
- Restartable runs and a complete victory/death loop
- No game assets or external services required

## Play

### Requirements

- Rust 1.88 or newer
- A terminal that supports ANSI colors and raw keyboard input

### Run from source

```sh
cargo run --release
```

### Controls

| Key | Action |
| --- | --- |
| `W` `A` `S` `D` or arrow keys | Move; walking into an enemy attacks it |
| `.` | Wait one turn |
| `Q` | Drink a healing flask |
| `F` | Unleash a damaging Veil pulse |
| `>` | Descend when standing on the stair tile |
| `?` | Show a brief hint |
| `Esc` | Quit |
| `R` | Start a new run after victory or defeat |

Flasks and focus are replenished as you descend. Earn experience by defeating enemies: each level increases your attack and maximum health, and fully restores your health.

## Development

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

## License

This project is released under the [Unlicense](LICENSE). You may use, modify, and distribute it without restriction.
