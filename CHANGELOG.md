# Changelog

## Unreleased

### Added
- Solutions never exceed 20 moves, the fewest that is always enough. They average 19.8.

### Fixed
- The new tables left out some positions that have several equivalent descriptions, which hid about 30% of the results of phase 1. This never affected whether a solution was correct.

### Changed
- Solving is about 22 times faster natively and 17 times faster in WebAssembly, despite the shorter solutions.
- Native builds use all cores for the hardest cubes, about one in 30, so the solution found for those can vary from call to call. The slowest of 100,000 random cubes took 36 ms.
- The WASM build uses 9.9 MB of memory instead of 16.2 MB, and starts in about 0.15 s. The file is about 8 MB.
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
