# Changelog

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
