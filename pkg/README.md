# wasm-rubiks-solver

A 2-phase Rubik's Cube solver written in Rust, compiled to WebAssembly. Solves any cube in at most 20 moves, the fewest that is always enough. Random scrambles take about 0.5 ms on average (1.7 ms in WebAssembly), and 99% of them less than 3 ms (20 ms in WebAssembly). Solutions are not guaranteed to be the shortest possible.

---

## How it works

Uses Herbert Kociemba's 2-phase algorithm, with four additions that do most of the work:

- **Near-exact pruning close to the goal.** All states within 7 moves of the end of phase 1, and within 9 moves of the end of phase 2, are stored in Bloom filters and ribbon filters, reduced by the cube's symmetries. Those last moves are pruned almost perfectly, and the last 5 moves of phase 1 are read from a list instead of searched.
- **Promising states first.** Farther from the end of phase 1, a small table predicts which states lead to many results. Those are searched first.
- **Six searches in one.** The cube and its inverse are each searched along three axes, side by side.
- **Closing moves.** Besides plain two-phase solutions, the search looks for ones that end with up to six extra moves after phase 2. Trying these is much cheaper than searching phase 1 deeper.

The search does not stop at a solution longer than 20 moves. Native builds search all but the easiest cubes on all cores. A few very symmetric cubes take much longer than nearly any random one: the superflip takes about 25 ms natively and 0.4 s in WebAssembly, and the slowest ones tried took 0.5 s and 3 s. Use `solve_profiled_with_time_limit` in Rust if that matters.

The tables take 2.6 MB: 2.2 MB from a file, and the rest built at startup. The WASM build with embedded tables uses 2.82 MB of memory in total.

**Two initialization modes:**

- **Embedded** — the tables that are slow to compute (2.2 MB) are compiled into the binary. The rest are generated at startup, in about 0.1 s.
- **Dynamic** — tables are passed in as a byte array at runtime via `new WasmSolver(bytes)`. Build without the default `embedded-tables` feature (see below) to get a WASM file of about 125 KB, and serve `pruning_tables.bin` separately.

---

## Benchmarks

100,000 random cubes (60 random turns each), solved one at a time, native build, Intel Core i7-1255U:

| Metric | Result |
|---|---|
| Solved | 100,000/100,000 |
| Mean solve time | 0.46 ms |
| Median / 99th percentile | 0.31 ms / 2.5 ms |
| Took over 5 ms | 319 (0.3%) |
| Slowest solve | 94 ms |
| Average solution length | 19.78 moves |
| Maximum solution length | 20 moves |

The WASM build averaged 1.7 ms over 25,000 scrambles in Node 18, with a median of 0.6 ms, a 99th percentile of 18 ms and a maximum of 89 ms. It always uses a single thread.

On x86-64, build with `-C target-feature=+ssse3,+popcnt` in `RUSTFLAGS`, as this repo does. Without it the average is about 40% higher.

### Compared with other solvers

The 10,000 random cubes in rob-twophase's `bench.cubes`, at most 20 moves, all run on the same laptop (i7-1255U). Every solution was checked. On one thread:

| Solver | Mean | Median | 99th percentile | Slowest | Tables |
|---|---|---|---|---|---|
| This solver | 1.38 ms | 0.52 ms | 13 ms | 123 ms | 2.6 MB |
| [min2phase](https://github.com/cs0x7f/min2phase) (Java) | 6.3 ms | 1.4 ms | 74 ms | 1,231 ms | 1.0 MB |
| [rob-twophase](https://github.com/efrantar/rob-twophase) | 1.07 ms | 0.16 ms | 15 ms | 228 ms | 676 MB |
| [cube20src](https://github.com/rokicki/cube20src) | 1.00 ms | 0.27 ms | 12 ms | 175 ms | 737 MB |

With all cores on one cube, this solver averages 0.46 ms and rob-twophase 0.31 ms, or 0.74 ms including the time it takes to start its threads. The other two solve each cube on one thread. Part of the gap to min2phase may be due to the language. Times were measured in microseconds inside each program, after a warm-up. They vary by a few percent between runs.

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

The WASM build embeds `pruning_tables.bin`, which is checked in. If you change the table layout or semantics, bump `TABLE_MAGIC` in `src/solver.rs`, run `cargo run --release` from the repo root to regenerate the file, and commit it before rebuilding the WASM package. `cargo test` fails if the file is out of date.

---

## License

MIT. See `Cargo.toml`.
