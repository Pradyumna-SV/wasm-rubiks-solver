mod solver;

#[cfg(target_arch = "wasm32")]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

pub use solver::{DominoSolver, SolveStats};

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = Date, js_name = now)]
    fn date_now() -> f64;
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instant(u64);

#[cfg(target_arch = "wasm32")]
impl Instant {
    pub fn now() -> Self {
        Self(date_now() as u64)
    }
    pub fn elapsed(&self) -> Duration {
        let now = date_now() as u64;
        let diff = now.saturating_sub(self.0);
        Duration::from_millis(diff)
    }
}

// ---------- 1. Move Enum & Arrays ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    U, U2, U3, D, D2, D3,
    F, F2, F3, B, B2, B3,
    L, L2, L3, R, R2, R3,
}

impl Move {
    pub fn to_str(self) -> &'static str {
        match self {
            Move::U => "U", Move::U2 => "U2", Move::U3 => "U'",
            Move::D => "D", Move::D2 => "D2", Move::D3 => "D'",
            Move::F => "F", Move::F2 => "F2", Move::F3 => "F'",
            Move::B => "B", Move::B2 => "B2", Move::B3 => "B'",
            Move::L => "L", Move::L2 => "L2", Move::L3 => "L'",
            Move::R => "R", Move::R2 => "R2", Move::R3 => "R'",
        }
    }
}

impl std::str::FromStr for Move {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "U" | "U1" => Ok(Move::U), "U2" => Ok(Move::U2), "U'" | "U3" | "Ui" => Ok(Move::U3),
            "D" | "D1" => Ok(Move::D), "D2" => Ok(Move::D2), "D'" | "D3" | "Di" => Ok(Move::D3),
            "F" | "F1" => Ok(Move::F), "F2" => Ok(Move::F2), "F'" | "F3" | "Fi" => Ok(Move::F3),
            "B" | "B1" => Ok(Move::B), "B2" => Ok(Move::B2), "B'" | "B3" | "Bi" => Ok(Move::B3),
            "L" | "L1" => Ok(Move::L), "L2" => Ok(Move::L2), "L'" | "L3" | "Li" => Ok(Move::L3),
            "R" | "R1" => Ok(Move::R), "R2" => Ok(Move::R2), "R'" | "R3" | "Ri" => Ok(Move::R3),
            _ => Err(()),
        }
    }
}



/// Parses a whitespace-separated scramble such as "R U R' F2".
/// Returns `None` if any token is not a valid move.
pub fn parse_moves(s: &str) -> Option<Vec<Move>> {
    s.split_whitespace().map(|word| word.parse().ok()).collect()
}

/// Formats moves in the notation [`parse_moves`] reads.
pub fn format_moves(moves: &[Move]) -> String {
    moves.iter().map(|m| m.to_str()).collect::<Vec<_>>().join(" ")
}

pub const PHASE1_MOVES: [Move; 18] = [
    Move::U, Move::U2, Move::U3, Move::D, Move::D2, Move::D3,
    Move::F, Move::F2, Move::F3, Move::B, Move::B2, Move::B3,
    Move::L, Move::L2, Move::L3, Move::R, Move::R2, Move::R3,
];

pub const PHASE2_MOVES: [Move; 10] = [
    Move::U, Move::U2, Move::U3, Move::D, Move::D2, Move::D3,
    Move::F2, Move::B2, Move::L2, Move::R2,
];

// ---------- 2. CubeState ----------

/// Highly optimized byte-array representation.
/// Move application is heavily vectorized by the compiler using these small arrays.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CubeState {
    pub ep: [u8; 12], // Edge permutations
    pub eo: [u8; 12], // Edge orientations (0..1)
    pub cp: [u8; 8],  // Corner permutations
    pub co: [u8; 8],  // Corner orientations (0..2)
}

impl Default for CubeState {
    fn default() -> Self {
        Self::new()
    }
}

impl CubeState {
    pub fn new() -> Self {
        Self {
            ep: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            eo: [0; 12],
            cp: [0, 1, 2, 3, 4, 5, 6, 7],
            co: [0; 8],
        }
    }

    pub fn is_solved(&self) -> bool { *self == Self::new() }

    /// Whether this state can be reached from the solved cube by legal turns.
    pub fn is_solvable(&self) -> bool {
        fn is_permutation(p: &[u8]) -> bool {
            let mut seen = [false; 12];
            p.iter().all(|&v| {
                (v as usize) < p.len() && !std::mem::replace(&mut seen[v as usize], true)
            })
        }
        fn is_odd(p: &[u8]) -> bool {
            let inversions: usize = (0..p.len())
                .map(|i| p[i + 1..].iter().filter(|&&v| v < p[i]).count())
                .sum();
            inversions % 2 == 1
        }
        is_permutation(&self.ep)
            && is_permutation(&self.cp)
            && self.eo.iter().all(|&o| o < 2)
            && self.co.iter().all(|&o| o < 3)
            && self.eo.iter().sum::<u8>() % 2 == 0
            && self.co.iter().sum::<u8>() % 3 == 0
            && is_odd(&self.ep) == is_odd(&self.cp)
    }

    pub fn edge_orientation_coord(&self) -> usize {
        let mut coord = 0;
        for (i, &eo_val) in self.eo.iter().take(11).enumerate() {
            coord |= (eo_val as usize) << i;
        }
        coord
    }

    pub fn corner_orientation_coord(&self) -> usize {
        let mut coord = 0;
        for &co_val in self.co.iter().take(7) {
            coord = coord * 3 + co_val as usize;
        }
        coord
    }

    pub fn slice_coord(&self) -> usize {
        let mut selected = [0usize; 4];
        let mut count = 0;
        for (i, &ep_val) in self.ep.iter().enumerate() {
            if ep_val >= 8 {
                selected[count] = i;
                count += 1;
            }
        }
        debug_assert_eq!(count, 4);
        let mut rank = 0;
        let mut previous = 0;
        let mut remaining = 4;
        for (idx, &position) in selected.iter().enumerate() {
            let start = if idx == 0 { 0 } else { previous + 1 };
            for x in start..position { rank += binomial(12 - x - 1, remaining - 1); }
            previous = position;
            remaining -= 1;
        }
        rank
    }

    pub fn corner_permutation_coord(&self) -> usize { permutation_rank(&self.cp) }

    pub fn ud_edge_permutation_coord(&self) -> usize {
        let mut edges = [0u8; 8];
        for (i, val) in edges.iter_mut().enumerate() {
            debug_assert!(self.ep[i] < 8);
            *val = self.ep[i];
        }
        permutation_rank(&edges)
    }

    pub fn slice_edge_permutation_coord(&self) -> usize {
        let mut edges = [0u8; 4];
        for (i, val) in edges.iter_mut().enumerate() {
            debug_assert!(self.ep[8 + i] >= 8);
            *val = self.ep[8 + i] - 8;
        }
        permutation_rank(&edges)
    }

    pub fn apply_state(&mut self, m: &CubeState) {
        let mut next_ep = [0u8; 12];
        let mut next_eo = [0u8; 12];
        for i in 0..12 {
            next_ep[i] = self.ep[m.ep[i] as usize];
            next_eo[i] = (self.eo[m.ep[i] as usize] + m.eo[i]) % 2;
        }
        let mut next_cp = [0u8; 8];
        let mut next_co = [0u8; 8];
        for i in 0..8 {
            next_cp[i] = self.cp[m.cp[i] as usize];
            next_co[i] = (self.co[m.cp[i] as usize] + m.co[i]) % 3;
        }
        self.ep = next_ep; self.eo = next_eo;
        self.cp = next_cp; self.co = next_co;
    }

    pub fn inverse(&self) -> Self {
        let mut inv_ep = [0u8; 12];
        let mut inv_eo = [0u8; 12];
        for (i, &ep_val) in self.ep.iter().enumerate() {
            inv_ep[ep_val as usize] = i as u8;
        }
        for (i, &val) in inv_ep.iter().enumerate() {
            inv_eo[i] = self.eo[val as usize];
        }
        let mut inv_cp = [0u8; 8];
        let mut inv_co = [0u8; 8];
        for (i, &cp_val) in self.cp.iter().enumerate() {
            inv_cp[cp_val as usize] = i as u8;
        }
        for (i, &val) in inv_cp.iter().enumerate() {
            let co_val = self.co[val as usize];
            inv_co[i] = (3 - co_val) % 3;
        }
        Self {
            ep: inv_ep,
            eo: inv_eo,
            cp: inv_cp,
            co: inv_co,
        }
    }

    pub fn apply_move(&mut self, m: Move) {
        let base = match m {
            Move::U | Move::U2 | Move::U3 => BASE_MOVES[0],
            Move::D | Move::D2 | Move::D3 => BASE_MOVES[1],
            Move::F | Move::F2 | Move::F3 => BASE_MOVES[2],
            Move::B | Move::B2 | Move::B3 => BASE_MOVES[3],
            Move::L | Move::L2 | Move::L3 => BASE_MOVES[4],
            Move::R | Move::R2 | Move::R3 => BASE_MOVES[5],
        };
        self.apply_state(&base);
        let power = match m {
            Move::U2|Move::D2|Move::F2|Move::B2|Move::L2|Move::R2 => 2,
            Move::U3|Move::D3|Move::F3|Move::B3|Move::L3|Move::R3 => 3,
            _ => 1,
        };
        for _ in 1..power { self.apply_state(&base); }
    }

    pub fn apply_moves(&self, moves: &[Move]) -> Self {
        let mut s = *self;
        for &m in moves { s.apply_move(m); }
        s
    }
}

// ---------- Facelets ----------
// 54 stickers in the order U1..U9, R1..R9, F1..F9, D1..D9, L1..L9, B1..B9. Each face reads
// left to right, top to bottom, as in the usual unfolded net (U above F, D below F, B right of R).

const FACE_LETTERS: [char; 6] = ['U', 'R', 'F', 'D', 'L', 'B'];

/// Sticker positions of each corner, U/D sticker first, then clockwise.
const CORNER_FACELETS: [[usize; 3]; 8] = [
    [8, 9, 20],   // URF
    [6, 18, 38],  // UFL
    [0, 36, 47],  // ULB
    [2, 45, 11],  // UBR
    [29, 26, 15], // DFR
    [27, 44, 24], // DLF
    [33, 53, 42], // DBL
    [35, 17, 51], // DRB
];

/// Sticker positions of each edge, reference sticker first.
const EDGE_FACELETS: [[usize; 2]; 12] = [
    [7, 19],  // UF
    [5, 10],  // UR
    [1, 46],  // UB
    [3, 37],  // UL
    [28, 25], // DF
    [32, 16], // DR
    [34, 52], // DB
    [30, 43], // DL
    [23, 12], // FR
    [21, 41], // FL
    [48, 14], // BR
    [50, 39], // BL
];

/// Finds which piece has these stickers, and how far it is rotated.
fn identify_piece<const N: usize>(stickers: [usize; N], pieces: &[[usize; N]]) -> Option<(u8, u8)> {
    pieces.iter().enumerate().find_map(|(piece, home)| {
        (0..N)
            .find(|&twist| (0..N).all(|n| stickers[(n + twist) % N] == home[n] / 9))
            .map(|twist| (piece as u8, twist as u8))
    })
}

/// The face whose colour each sticker has.
fn pieces_to_facelets(cube: &CubeState) -> [usize; 54] {
    let mut faces: [usize; 54] = std::array::from_fn(|i| i / 9);
    for (i, positions) in CORNER_FACELETS.iter().enumerate() {
        for n in 0..3 {
            faces[positions[(n + cube.co[i] as usize) % 3]] = CORNER_FACELETS[cube.cp[i] as usize][n] / 9;
        }
    }
    for (i, positions) in EDGE_FACELETS.iter().enumerate() {
        for n in 0..2 {
            faces[positions[(n + cube.eo[i] as usize) % 2]] = EDGE_FACELETS[cube.ep[i] as usize][n] / 9;
        }
    }
    faces
}

/// The inverse of [`pieces_to_facelets`], for stickers known to form real pieces.
fn facelets_to_pieces(faces: &[usize; 54]) -> CubeState {
    let mut cube = CubeState::new();
    for (i, positions) in CORNER_FACELETS.iter().enumerate() {
        (cube.cp[i], cube.co[i]) =
            identify_piece(positions.map(|p| faces[p]), &CORNER_FACELETS).expect("a real corner");
    }
    for (i, positions) in EDGE_FACELETS.iter().enumerate() {
        (cube.ep[i], cube.eo[i]) =
            identify_piece(positions.map(|p| faces[p]), &EDGE_FACELETS).expect("a real edge");
    }
    cube
}

/// Position and outward normal of each sticker, with x right, y up and z towards the viewer.
fn sticker_geometry(index: usize) -> ([i32; 3], [i32; 3]) {
    let (row, column) = ((index % 9 / 3) as i32 - 1, (index % 3) as i32 - 1);
    match index / 9 {
        0 => ([column, 1, row], [0, 1, 0]),
        1 => ([1, -row, -column], [1, 0, 0]),
        2 => ([column, -row, 1], [0, 0, 1]),
        3 => ([column, -1, -row], [0, -1, 0]),
        4 => ([-1, -row, column], [-1, 0, 0]),
        _ => ([-column, -row, -1], [0, 0, -1]),
    }
}

fn face_names(faces: &[usize]) -> String {
    faces.iter().map(|&f| FACE_LETTERS[f].to_string()).collect::<Vec<_>>().join("-")
}

impl CubeState {
    /// Reads a cube from its 54 stickers, each named by the face whose centre has that colour
    /// (`U`, `R`, `F`, `D`, `L` or `B`), listed face by face in that order.
    /// The error describes what is wrong if this is not a solvable cube.
    pub fn from_facelets(facelets: &str) -> Result<Self, String> {
        let faces: Vec<usize> = facelets
            .chars()
            .map(|c| {
                FACE_LETTERS.iter().position(|&f| f == c)
                    .ok_or_else(|| format!("'{c}' is not a face; use U, R, F, D, L or B."))
            })
            .collect::<Result<_, _>>()?;
        if faces.len() != 54 {
            return Err(format!("Expected 54 stickers, got {}.", faces.len()));
        }
        for (face, letter) in FACE_LETTERS.iter().enumerate() {
            if faces[face * 9 + 4] != face {
                return Err(format!("The centre of the {letter} face must be {letter}."));
            }
            let count = faces.iter().filter(|&&f| f == face).count();
            if count != 9 {
                return Err(format!("Each colour must appear 9 times, but {letter} appears {count} times."));
            }
        }

        let mut cube = Self::new();
        let mut corner_at = [const { None }; 8];
        for (i, positions) in CORNER_FACELETS.iter().enumerate() {
            let place = face_names(&positions.map(|p| p / 9));
            let (piece, twist) = identify_piece(positions.map(|p| faces[p]), &CORNER_FACELETS)
                .ok_or_else(|| format!("The {place} corner has colours no real corner has."))?;
            if let Some(other) = corner_at[piece as usize].replace(place.clone()) {
                return Err(format!("The {other} and {place} corners are the same piece."));
            }
            cube.cp[i] = piece;
            cube.co[i] = twist;
        }
        let mut edge_at = [const { None }; 12];
        for (i, positions) in EDGE_FACELETS.iter().enumerate() {
            let place = face_names(&positions.map(|p| p / 9));
            let (piece, flip) = identify_piece(positions.map(|p| faces[p]), &EDGE_FACELETS)
                .ok_or_else(|| format!("The {place} edge has colours no real edge has."))?;
            if let Some(other) = edge_at[piece as usize].replace(place.clone()) {
                return Err(format!("The {other} and {place} edges are the same piece."));
            }
            cube.ep[i] = piece;
            cube.eo[i] = flip;
        }

        let problem = if cube.co.iter().sum::<u8>() % 3 != 0 {
            "a corner is twisted in place"
        } else if cube.eo.iter().sum::<u8>() % 2 != 0 {
            "an edge is flipped in place"
        } else if !cube.is_solvable() {
            "two pieces are swapped"
        } else {
            return Ok(cube);
        };
        Err(format!(
            "This cube can't be solved by turning: {problem}. Check the stickers, or the cube may have been reassembled wrongly."
        ))
    }

    /// The 54 stickers of this cube, in the format [`Self::from_facelets`] reads.
    pub fn to_facelets(&self) -> String {
        pieces_to_facelets(self).iter().map(|&f| FACE_LETTERS[f]).collect()
    }
}

// ---------- 3. Coordinate Decoders ----------

/// Decodes an EO coordinate (0..2048) → 12-element orientation array.
fn decode_eo_coord(coord: usize) -> [u8; 12] {
    let mut eo = [0u8; 12];
    let mut parity = 0usize;
    for (i, val) in eo.iter_mut().take(11).enumerate() {
        *val = ((coord >> i) & 1) as u8;
        parity += *val as usize;
    }
    eo[11] = (parity % 2) as u8;
    eo
}

/// Decodes a CO coordinate (0..2187) → 8-element orientation array.
fn decode_co_coord(coord: usize) -> [u8; 8] {
    let mut co = [0u8; 8];
    let mut remaining = coord;
    let mut sum = 0usize;
    for (i, val) in co.iter_mut().take(7).enumerate() {
        let d = 3usize.pow((6 - i) as u32);
        *val = (remaining / d) as u8;
        remaining %= d;
        sum += *val as usize;
    }
    co[7] = ((3 - sum % 3) % 3) as u8;
    co
}

/// Decodes a slice combination rank (0..495) → which of the 12 positions hold slice edges.
fn decode_slice_coord(mut rank: usize) -> [bool; 12] {
    let mut is_slice = [false; 12];
    let mut remaining_k = 4usize;
    let mut x = 0usize;
    while remaining_k > 0 && x < 12 {
        let c = binomial(12 - x - 1, remaining_k - 1);
        if rank < c { is_slice[x] = true; remaining_k -= 1; }
        else { rank -= c; }
        x += 1;
    }
    is_slice
}

/// Decodes a Lehmer-code rank → permutation of 0..N.
fn decode_permutation<const N: usize>(mut rank: usize) -> [u8; N] {
    let mut perm = [0u8; N];
    let mut used = [false; N];
    for (i, p_val) in perm.iter_mut().enumerate() {
        let f = factorial(N - i - 1);
        let mut k = rank / f;
        rank %= f;
        for (j, u_val) in used.iter_mut().enumerate() {
            if !*u_val {
                if k == 0 { *p_val = j as u8; *u_val = true; break; }
                k -= 1;
            }
        }
    }
    perm
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub struct WasmSolver {
    solver: DominoSolver,
}

#[cfg(target_arch = "wasm32")]
fn from_tables(data: impl Into<std::borrow::Cow<'static, [u8]>>) -> Result<WasmSolver, String> {
    DominoSolver::try_from_bytes(data)
        .map(|solver| WasmSolver { solver })
        .ok_or_else(|| "Failed to load tables from bytes: signature or size mismatch".to_string())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl WasmSolver {
    /// Create a new solver instance by loading precomputed pruning tables from the provided byte slice.
    #[wasm_bindgen(constructor)]
    pub fn new_with_bytes(data: Vec<u8>) -> Result<WasmSolver, String> {
        from_tables(data)
    }

    /// Solve a scramble given as a space-separated string (e.g. "R U R' F2").
    /// Returns the space-separated solution moves, or None/null if no solution is found or the scramble is invalid.
    pub fn solve(&self, scramble: &str) -> Option<String> {
        let cube = CubeState::new().apply_moves(&parse_moves(scramble)?);
        self.solver.solve(&cube).map(|solution| format_moves(&solution))
    }

    /// Solve a cube given as 54 stickers in the order U, R, F, D, L, B (9 per face, read left to
    /// right and top to bottom), each named by the face whose centre has that colour.
    /// Throws a message describing the problem if this is not a solvable cube.
    pub fn solve_facelets(&self, facelets: &str) -> Result<String, String> {
        let cube = CubeState::from_facelets(facelets)?;
        self.solver.solve(&cube)
            .map(|solution| format_moves(&solution))
            .ok_or_else(|| "No solution found.".to_string())
    }
}

#[cfg(all(target_arch = "wasm32", feature = "embedded-tables"))]
#[wasm_bindgen]
impl WasmSolver {
    /// Create a new solver instance with embedded tables (compiled into the WASM binary).
    pub fn new_embedded() -> Result<WasmSolver, String> {
        from_tables(&include_bytes!("../pruning_tables.bin")[..])
    }
}

// ---------- 4. Utilities ----------

fn permutation_rank<const N: usize>(perm: &[u8; N]) -> usize {
    let mut rank = 0;
    for i in 0..N {
        let mut smaller = 0;
        for j in i+1..N { if perm[j] < perm[i] { smaller += 1; } }
        rank += smaller * factorial(N - i - 1);
    }
    rank
}
fn factorial(n: usize) -> usize { (1..=n).product() }
fn binomial(n: usize, k: usize) -> usize {
    if k > n { return 0; }
    if k == 0 || k == n { return 1; }
    let k = k.min(n - k);
    let mut r = 1;
    for i in 1..=k { r = r * (n + 1 - i) / i; }
    r
}


// ---------- 5. BASE_MOVES ----------
// Index map: Edges: UF,UR,UB,UL,DF,DR,DB,DL,FR,FL,BR,BL
//            Corners: URF,UFL,ULB,UBR,DFR,DFL,DBL,DBR

const BASE_MOVES: [CubeState; 6] = [
    // U
    CubeState { ep:[1,2,3,0,4,5,6,7,8,9,10,11], eo:[0;12], cp:[3,0,1,2,4,5,6,7], co:[0;8] },
    // D
    CubeState { ep:[0,1,2,3,7,4,5,6,8,9,10,11], eo:[0;12], cp:[0,1,2,3,5,6,7,4], co:[0;8] },
    // F
    CubeState {
        ep:[9,1,2,3,8,5,6,7,0,4,10,11], eo:[1,0,0,0,1,0,0,0,1,1,0,0],
        cp:[1,5,2,3,0,4,6,7], co:[1,2,0,0,2,1,0,0],
    },
    // B
    CubeState {
        ep:[0,1,10,3,4,5,11,7,8,9,6,2], eo:[0,0,1,0,0,0,1,0,0,0,1,1],
        cp:[0,1,3,7,4,5,2,6], co:[0,0,1,2,0,0,2,1],
    },
    // L
    CubeState {
        ep:[0,1,2,11,4,5,6,9,8,3,10,7], eo:[0;12],
        cp:[0,2,6,3,4,1,5,7], co:[0,1,2,0,0,2,1,0],
    },
    // R
    CubeState {
        ep:[0,8,2,3,4,10,6,7,5,9,1,11], eo:[0;12],
        cp:[4,1,2,0,7,5,6,3], co:[2,0,0,1,1,0,0,2],
    },
];






/// Compiles and runs the Rust example in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
