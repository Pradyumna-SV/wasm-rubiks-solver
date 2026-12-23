# Changelog

## Unreleased

### Added
- Solutions never exceed 20 moves, the fewest that is always enough. They average 19.8.

### Fixed
- The new tables left out some positions that have several equivalent descriptions, which hid about 30% of the results of phase 1. This never affected whether a solution was correct.

### Changed
- Solving is about 50 times faster natively and 18 times faster in WebAssembly, despite the shorter solutions. 99% of random cubes take less than 3 ms natively, and the slowest of 100,000 took 94 ms.
- Native builds use all cores for all but the easiest cubes, so the solution found can vary from call to call.
- The WASM build uses 2.82 MB of memory instead of 16.2 MB, and starts in about 0.1 s. The file is 2.3 MB.
- The WASM build needs a browser with WebAssembly SIMD (Chrome 91, Firefox 89, Safari 16.4 or later).

### Changed (breaking)
- `pruning_tables.bin` has a new format. Files from earlier versions are not accepted.
- `DominoSolver::try_from_bytes` and `new_from_bytes` take owned or `'static` data.
- `SolveStats` has fewer fields.

## 0.2.0

**Upgrade from 0.1.0: most of its solutions do not solve a real cube.**

### Fixed
- U and D turned the edges the opposite way from the corners. All turns are now tested against an independent 3D model.
- Unsolvable cube states are rejected instead of being searched.

### Added
- Solve a cube from its sticker colours: `solve_facelets` in JavaScript, `CubeState::from_facelets` and `to_facelets` in Rust.
- `parse_moves`, `format_moves`, `CubeState::is_solvable`, `DominoSolver::generate`, `try_from_bytes` and `to_bytes`.
- The default `embedded-tables` feature. Turn it off for a WASM file of about 45 KB that takes the tables at runtime.

### Changed (breaking)
- `pruning_tables.bin` files from 0.1.0 are not accepted. The native solver regenerates its own.
- When a time limit runs out, `solve_profiled_with_time_limit` returns no solution instead of the best so far.
- Removed `CubeState::from_face_map`, `TableStats` and `DominoSolver::load_from_bytes` (use `try_from_bytes`).
