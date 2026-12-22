# wasm-rubiks-solver

A 2-phase Rubik's Cube solver written in Rust, compiled to WebAssembly. Solves random scrambles in roughly 20–30 ms on average, with solutions averaging about 20.5 moves (typically 18–22, occasionally 23). Solutions are short but not guaranteed optimal.

---

## How it works

Uses Herbert Kociemba's 2-phase algorithm: an iterative-deepening search in each phase, pruned with precomputed distance tables. Redundant branches are eliminated via precomputed allowed-moves tables. The WASM build replaces unavailable system timing APIs with `Date.now()`.

**Two initialization modes:**

- **Embedded** — pruning tables (~7.4 MB) are compiled into the binary. Single-file, no network requests at startup.
- **Dynamic** — tables are passed in as a byte array at runtime via `new WasmSolver(bytes)`. Build without the default `embedded-tables` feature (see below) to get a WASM file of about 45 KB, and serve `pruning_tables.bin` separately.

---

## Benchmarks

1,000 random cubes (60 random turns each), solved one at a time on a single thread, native build, Intel Core i7-1255U:

| Metric | Result |
|---|---|
| Solved | 1000/1000 |
| Mean solve time | 20 ms |
| Median / 95th percentile | 15 ms / 45 ms |
| Slowest solve | 359 ms |
| Average solution length | 20.55 moves |
| Maximum solution length | 23 moves |

The WASM build averaged about 30 ms over 300 scrambles in Node 18.

---

## JavaScript / TypeScript

```bash
npm install wasm-rubiks-solver
```

```javascript
import init, { WasmSolver } from './pkg/wasm_rubiks_solver.js';

async function run() {
    await init();

    const solver = WasmSolver.new_embedded();

    const scramble = "R U R' U' F' U2 F";
    const solution = solver.solve(scramble);

    console.log(`Solution: ${solution}`); // e.g. "F U2 F' U R U' R'"
}
```

---

## Rust

```toml
[dependencies]
wasm-rubiks-solver = "0.1.0"
```

```rust
use wasm_rubiks_solver::{CubeState, DominoSolver, Move};

fn main() {
    let solver = DominoSolver::new();

    let mut cube = CubeState::new();
    cube.apply_move(Move::R);
    cube.apply_move(Move::U);
    cube.apply_move(Move::R3); // R'

    if let Some(solution) = solver.solve(&cube) {
        println!("Solution: {:?}", solution);
    }
}
```

---

## Building from source

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install wasm-pack
cargo install wasm-pack

# Build WASM package (output in ./pkg/)
wasm-pack build --target web --release

# Same, without the embedded tables (dynamic mode only)
wasm-pack build --target web --release -- --no-default-features

# Run the tests
cargo test

# Run benchmarks
cargo run --release -- competition
```

The WASM build embeds `pruning_tables.bin`, which is checked in. If you change the table layout or semantics, bump `TABLE_MAGIC` in `src/lib.rs`, run `cargo run --release` from the repo root to regenerate the file, and commit it before rebuilding the WASM package. `cargo test` fails if the file is out of date.

---

## License

MIT. See `Cargo.toml`.
