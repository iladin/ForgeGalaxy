# ForgeGalaxy

A dependency-free Rust space empire simulation with industrial logistics and programmable ships.

## Run

`cargo run --release` or download a Windows/Linux executable from a successful [CI run](https://github.com/iladin/ForgeGalaxy/actions). Run tests with `cargo test`.

## Commands

- `map`, `inspect SECTOR`, `tick N`, `help`, `quit`
- `build SECTOR`, `install SECTOR PLANT`, `buy SECTOR`
- `route SHIP MINE HOME`, `haul SHIP GOOD FROM TO`, `unload SHIP`, `idle SHIP`
- `auto SHIP HOME`: mine nearest eligible deposit.
- `supply SHIP GOOD HOME RESERVE`: replenish inventory using 20-unit shipments.
- `policy SECTOR GOOD LOW HIGH`, `policy SECTOR GOOD off`: keep a colony's stock between two levels.
- `network SHIP`: freighter fills the nearest shortage below a policy's LOW level.
- `merchant SHIP`: freighter takes the shortage route with the best price spread for its distance, and picks again after every delivery.
- `program SHIP`: inspect automation and script program counter.
- `script SHIP INSTRUCTIONS`: assign a semicolon-separated program.

Network and merchant freighters only move stock above the source colony's HIGH level, or above 20 if it has no policy. Hauling does not earn credits; markets do.

Goods: ore, metal, parts, energy. Plants: solar, refinery, assembler, market, yard.

## Script example

```text
script 0 ifstock metal 0 20 2;wait;mine 0;jump 0
tick 100
program 0
```

Instructions: mine HOME; supply GOOD HOME RESERVE; ifstock GOOD SECTOR AMOUNT LINE; jump LINE; wait.
Jump addresses are zero-based. Inventory branches test strictly below the threshold. Scripts execute up to 32 instructions per decision, with at most 64 instructions per program. A selected mission completes its shipment before the VM resumes. Wait yields one decision. Programs may only reference owned colonies. Manual reassignment requires empty cargo.

## Roadmap

- v0.3: autonomous mining, supply and bounded scripting.
- v0.4: fleet warfare and territorial control.
- v0.5: graphical interface.
- v0.6: local LLM civilizations.
- v1.0: persistence and diplomacy.
