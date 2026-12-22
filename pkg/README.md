# wasm-rubiks-solver

A 2-phase Rubik's Cube solver written in Rust, compiled to WebAssembly. Solves random scrambles in about 0.4 ms on average (0.6 ms in WebAssembly), with solutions averaging about 21.1 moves (typically 20–22, rarely 23). Solutions are short but not guaranteed optimal.

---

## How it works

Uses Herbert Kociemba's 2-phase algorithm, with three additions that do most of the work:

- **Exact distances near the goal.** All states within 7 moves of the end of phase 1, and within 9 moves of the end of phase 2, are stored in compact hash tables, reduced by the cube's symmetries. Those last moves are pruned almost perfectly.
- **Six searches in one.** The cube and its inverse are each searched along three axes, and the shortest phase 1 wins.
- **Promising results first.** A cheap estimate predicts which phase-1 results have a short finish, and decides how deeply to search each one.

The solver uses about 9.5 MB of tables. The WASM build uses 9.9 MB of memory in total.

**Two initialization modes:**

- **Embedded** — the tables that are slow to compute (~5 MB) are compiled into the binary. The rest are generated at startup, in about 0.4 s.
- **Dynamic** — tables are passed in as a byte array at runtime via `new WasmSolver(bytes)`. Build without the default `embedded-tables` feature (see below) to get a WASM file of about 90 KB, and serve `pruning_tables.bin` separately.

---

## Benchmarks

1,000 random cubes (60 random turns each), solved one at a time on a single thread, native build, Intel Core i7-1255U:

| Metric | Result |
|---|---|
| Solved | 1000/1000 |
| Mean solve time | 0.41 ms |
| Median / 95th percentile | 0.27 ms / 1.3 ms |
| Slowest solve | 2.8 ms |
| Average solution length | 21.12 moves |
| Maximum solution length | 23 moves |

The WASM build averaged 0.57 ms over 3,000 scrambles in Node 18. A single solve on an idle page takes longer, around 1–2 ms, because the CPU caches are cold.

The WASM build needs a browser with WebAssembly SIMD (Chrome 91, Firefox 89, Safari 16.4 or later).

---

## JavaScript / TypeScript

```bash
npm install wasm-rubiks-solver
```

```javascript
import init, { WasmSolver } from 'wasm-rubiks-solver';

async function run() {
    await init();

    const solver = WasmSolver.new_embedded();

    const scramble = "R U R' U' F' U2 F";
    const solution = solver.solve(scramble);

    console.log(`Solution: ${solution}`);

    // Or describe a real cube by its 54 stickers: the U, R, F, D, L and B faces in turn, each read
    // left to right, top to bottom. Name each sticker by the face whose centre has that colour.
    // Throws a message saying what is wrong if the cube is not solvable.
    const facelets = "UUFUUFUUFRRRRRRRRRFFDFFDFFDDDBDDBDDBLLLLLLLLLUBBUBBUBB";
    console.log(solver.solve_facelets(facelets)); // "R'"
}
```

From Rust, use `CubeState::from_facelets` and `CubeState::to_facelets`.

---

## Rust

```toml
[dependencies]
wasm-rubiks-solver = "0.2.0"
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
