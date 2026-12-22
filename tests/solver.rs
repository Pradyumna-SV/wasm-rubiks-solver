use std::sync::OnceLock;
use std::time::Duration;
use wasm_rubiks_solver::{format_moves, parse_moves, CubeState, DominoSolver, Move, PHASE1_MOVES, PHASE2_MOVES};

const TABLES: &[u8] = include_bytes!("../pruning_tables.bin");

fn solver() -> &'static DominoSolver {
    static SOLVER: OnceLock<DominoSolver> = OnceLock::new();
    SOLVER.get_or_init(|| DominoSolver::new_from_bytes(TABLES))
}

fn scrambled(moves: &str) -> CubeState {
    CubeState::new().apply_moves(&parse_moves(moves).unwrap())
}

fn solve_checked(cube: &CubeState) -> Vec<Move> {
    let solution = solver().solve(cube).expect("solvable cube");
    assert!(cube.apply_moves(&solution).is_solved(), "{solution:?} does not solve the cube");
    assert!(solution.len() <= 20, "{} moves", solution.len());
    solution
}

fn random_cubes(count: usize) -> impl Iterator<Item = CubeState> {
    let mut x = 0x1234567u64;
    (0..count).map(move |_| {
        let mut cube = CubeState::new();
        for _ in 0..60 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            cube.apply_move(PHASE1_MOVES[(x >> 20) as usize % PHASE1_MOVES.len()]);
        }
        cube
    })
}

#[test]
fn turns_have_the_right_order() {
    for m in PHASE1_MOVES {
        let four = CubeState::new().apply_moves(&[m; 4]);
        assert!(four.is_solved(), "{m:?} x4");
        assert!(!CubeState::new().apply_moves(&[m]).is_solved(), "{m:?}");
    }
    // Known orders of short sequences. The 3D model in tests/facelets.rs checks directions.
    for (sequence, order) in [("R U R' U'", 6), ("R U", 105), ("R U'", 63), ("R2 U2", 6), ("R L", 4)] {
        let moves = parse_moves(sequence).unwrap();
        let mut cube = CubeState::new();
        let actual = (1..).find(|_| {
            cube = cube.apply_moves(&moves);
            cube.is_solved()
        });
        assert_eq!(actual, Some(order), "{sequence}");
    }
}

#[test]
fn inverse_undoes_a_state() {
    for cube in random_cubes(50) {
        let mut product = cube;
        product.apply_state(&cube.inverse());
        assert!(product.is_solved());
    }
}

#[test]
fn parses_every_move_and_rejects_junk() {
    for m in PHASE1_MOVES {
        assert_eq!(m.to_str().parse(), Ok(m));
    }
    assert_eq!(parse_moves("  R  U2\tF' "), Some(vec![Move::R, Move::U2, Move::F3]));
    assert_eq!(parse_moves(""), Some(vec![]));
    assert_eq!(format_moves(&[Move::R, Move::U2, Move::F3]), "R U2 F'");
    for bad in ["r", "R4", "X", "R U Q", "RU", "R''"] {
        assert_eq!(parse_moves(bad), None, "{bad}");
    }
}

#[test]
fn solved_cube_needs_no_moves() {
    assert!(solve_checked(&CubeState::new()).is_empty());
    assert!(solve_checked(&scrambled("R L U U' L' R'")).is_empty());
}

#[test]
fn one_and_two_move_scrambles_are_solved_optimally() {
    for a in PHASE1_MOVES {
        let one = CubeState::new().apply_moves(&[a]);
        assert_eq!(solve_checked(&one).len(), 1, "{a:?}");
        for b in PHASE1_MOVES {
            let same_face = a as u8 / 3 == b as u8 / 3;
            let length = solve_checked(&one.apply_moves(&[b])).len();
            assert!(length <= if same_face { 1 } else { 2 }, "{a:?} {b:?}: {length}");
        }
    }
}

#[test]
fn random_cubes_are_solved_without_redundant_moves() {
    for cube in random_cubes(3000) {
        let solution = solve_checked(&cube);
        for pair in solution.windows(2) {
            assert_ne!(pair[0] as u8 / 3, pair[1] as u8 / 3, "{solution:?}");
        }
        // Nor split around a turn of the opposite face, as in F B F2.
        for w in solution.windows(3) {
            let face = |i: usize| w[i] as u8 / 3;
            assert!(face(0) != face(2) || face(0) / 2 != face(1) / 2, "{solution:?}");
        }
    }
}

#[test]
fn unsolvable_states_are_rejected() {
    let solved = CubeState::new();
    let mut flipped_edge = solved;
    flipped_edge.eo[0] = 1;
    let mut twisted_corner = solved;
    twisted_corner.co[0] = 1;
    let mut swapped_edges = solved;
    swapped_edges.ep.swap(0, 1);
    let mut duplicate_corner = solved;
    duplicate_corner.cp[0] = 1;
    let mut out_of_range = solved;
    out_of_range.ep[0] = 200;
    let mut bad_orientation = solved;
    bad_orientation.eo[0] = 2;

    for cube in [
        flipped_edge, twisted_corner, swapped_edges, duplicate_corner, out_of_range, bad_orientation,
    ] {
        assert!(!cube.is_solvable());
        assert!(solver().solve(&cube).is_none());
    }
    assert!(random_cubes(100).all(|cube| cube.is_solvable()));
}

#[test]
fn time_limit_stops_the_search() {
    let cube = random_cubes(1).next().unwrap();
    let (solution, stats) = solver().solve_profiled_with_time_limit(&cube, Some(Duration::ZERO));
    assert!(solution.is_none());
    assert!(stats.timed_out);
}

/// Fails if the tables change without `pruning_tables.bin` being regenerated.
#[test]
fn checked_in_tables_are_up_to_date() {
    assert!(DominoSolver::generate().to_bytes() == TABLES);
}

#[test]
fn invalid_table_data_is_rejected() {
    assert!(DominoSolver::try_from_bytes(&[][..]).is_none());
    assert!(DominoSolver::try_from_bytes(&TABLES[..TABLES.len() - 1]).is_none());
    let mut wrong_magic = TABLES.to_vec();
    wrong_magic[0] ^= 1;
    assert!(DominoSolver::try_from_bytes(wrong_magic).is_none());
}

/// Every edge flipped in place. It needs all 20 moves, and so do most cubes a move or two from it.
#[test]
fn hardest_cubes_are_solved_within_20_moves() {
    let mut superflip = CubeState::new();
    superflip.eo = [1; 12];
    assert_eq!(solve_checked(&superflip).len(), 20);
    for m in PHASE1_MOVES {
        solve_checked(&superflip.apply_moves(&[m]));
        solve_checked(&superflip.apply_moves(&[m, Move::R, Move::U]));
    }
}

/// Very symmetric cubes reach the last stages of the search, which run on several threads.
#[test]
fn slow_symmetric_cubes_are_solved_or_time_out() {
    let slow = [
        "RFLLURDBDBDDBRFUUFRDLLFRBUBRBLLDRUFUDDBFLBFUUFDFRBLLUR",
        "RBLRULFFFDDBFRBUUBRDLRFLRULFFFRDLRBLBDDBLFBUUDDDLBRUUU",
        "RBFLURBFLBDUBRFBUDRDURFLRUDBFLLDRRBFFDUFLBFUDLDULBRLUD",
    ];
    for facelets in slow {
        let cube = CubeState::from_facelets(facelets).unwrap();
        solve_checked(&cube);
        let limit = Duration::from_millis(20);
        let (solution, stats) = solver().solve_profiled_with_time_limit(&cube, Some(limit));
        assert_eq!(solution.is_none(), stats.timed_out);
        assert!(stats.total_elapsed < Duration::from_secs(1), "{:?}", stats.total_elapsed);
    }
}

/// Cubes already in the phase-2 subgroup, or a few moves from it, take unusual search paths.
#[test]
fn special_cubes_are_solved() {
    let mut x = 0xBEEFu64;
    for i in 0..300 {
        let mut cube = CubeState::new();
        for step in 0..40 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let choices: &[Move] = if step < 36 + i % 5 { &PHASE2_MOVES } else { &PHASE1_MOVES };
            cube.apply_move(choices[(x >> 20) as usize % choices.len()]);
        }
        solve_checked(&cube);
    }
}
