use std::collections::VecDeque;
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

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

// ---------- Constants ----------

/// How far past the minimum phase-1 depth to look. Higher is slower but finds shorter solutions.
const PHASE1_EXTRA_OPTIMIZATION_DEPTH: usize = 1;
/// Every cube can reach the phase-2 subgroup within 12 moves, and be solved within 18 from there.
const MAX_PHASE1_DEPTH: usize = 12;
const MAX_PHASE2_DEPTH: usize = 18;

const EDGE_ORIENTATION_COUNT: usize = 2048;    // 2^11
const CORNER_ORIENTATION_COUNT: usize = 2187;  // 3^7
const SLICE_COMBINATION_COUNT: usize = 495;    // C(12,4)
const CORNER_PERMUTATION_COUNT: usize = 40320; // 8!
const UD_EDGE_PERMUTATION_COUNT: usize = 40320; // 8!
const SLICE_EDGE_PERMUTATION_COUNT: usize = 24; // 4!
const PHASE1_MOVE_COUNT: usize = 18;
const PHASE2_MOVE_COUNT: usize = 10;
const PRUNE_UNKNOWN: u8 = u8::MAX;

const TABLE_CACHE_PATH: &str = "pruning_tables.bin";
/// Bump whenever table layout or semantics change to force regeneration.
const TABLE_MAGIC: &[u8; 12] = b"RUBIK2PH_V5\0";
/// Combined Phase-2 edge prune table size: ud (40320) × slice_ep (24).
const PHASE2_UD_SLICE_EP_SIZE: usize = UD_EDGE_PERMUTATION_COUNT * SLICE_EDGE_PERMUTATION_COUNT;
/// Combined Phase-2 corner prune table size: cp (40320) × slice_ep (24).
const PHASE2_CP_SEP_SIZE: usize = CORNER_PERMUTATION_COUNT * SLICE_EDGE_PERMUTATION_COUNT;

/// rank({8,9,10,11}) in C(12,4) — the slice coord value for the solved state.
const SOLVED_SLICE_COORD: u16 = 494;

/// Face index per move: U=0, D=1, F=2, B=3, L=4, R=5.  axis = face / 2.
const PHASE1_MOVE_FACES: [u8; PHASE1_MOVE_COUNT] = [
    0, 0, 0,  // U, U2, U3
    1, 1, 1,  // D, D2, D3
    2, 2, 2,  // F, F2, F3
    3, 3, 3,  // B, B2, B3
    4, 4, 4,  // L, L2, L3
    5, 5, 5,  // R, R2, R3
];
const PHASE2_MOVE_FACES: [u8; PHASE2_MOVE_COUNT] = [
    0, 0, 0,  // U, U2, U3
    1, 1, 1,  // D, D2, D3
    2,        // F2
    3,        // B2
    4,        // L2
    5,        // R2
];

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

pub const PHASE1_MOVES: [Move; PHASE1_MOVE_COUNT] = [
    Move::U, Move::U2, Move::U3, Move::D, Move::D2, Move::D3,
    Move::F, Move::F2, Move::F3, Move::B, Move::B2, Move::B3,
    Move::L, Move::L2, Move::L3, Move::R, Move::R2, Move::R3,
];

pub const PHASE2_MOVES: [Move; PHASE2_MOVE_COUNT] = [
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
        let mut faces: [usize; 54] = std::array::from_fn(|i| i / 9);
        for (i, positions) in CORNER_FACELETS.iter().enumerate() {
            for n in 0..3 {
                faces[positions[(n + self.co[i] as usize) % 3]] = CORNER_FACELETS[self.cp[i] as usize][n] / 9;
            }
        }
        for (i, positions) in EDGE_FACELETS.iter().enumerate() {
            for n in 0..2 {
                faces[positions[(n + self.eo[i] as usize) % 2]] = EDGE_FACELETS[self.ep[i] as usize][n] / 9;
            }
        }
        faces.iter().map(|&f| FACE_LETTERS[f]).collect()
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

// ---------- 4. Move Table Builders ----------

/// `eo_move[eo][mi]` → new EO coord after Phase-1 move mi.
fn build_eo_move_table() -> Vec<[u16; PHASE1_MOVE_COUNT]> {
    let mut t = vec![[0u16; PHASE1_MOVE_COUNT]; EDGE_ORIENTATION_COUNT];
    for (coord, row) in t.iter_mut().enumerate() {
        let mut base = CubeState::new();
        base.eo = decode_eo_coord(coord);
        for (mi, &mv) in PHASE1_MOVES.iter().enumerate() {
            let mut s = base; s.apply_move(mv);
            row[mi] = s.edge_orientation_coord() as u16;
        }
    }
    t
}

/// `co_move[co][mi]` → new CO coord after Phase-1 move mi.
fn build_co_move_table() -> Vec<[u16; PHASE1_MOVE_COUNT]> {
    let mut t = vec![[0u16; PHASE1_MOVE_COUNT]; CORNER_ORIENTATION_COUNT];
    for (coord, row) in t.iter_mut().enumerate() {
        let mut base = CubeState::new();
        base.co = decode_co_coord(coord);
        for (mi, &mv) in PHASE1_MOVES.iter().enumerate() {
            let mut s = base; s.apply_move(mv);
            row[mi] = s.corner_orientation_coord() as u16;
        }
    }
    t
}

/// `slice_move[slice][mi]` → new slice coord after Phase-1 move mi.
fn build_slice_move_table() -> Vec<[u16; PHASE1_MOVE_COUNT]> {
    let mut t = vec![[0u16; PHASE1_MOVE_COUNT]; SLICE_COMBINATION_COUNT];
    for (coord, row) in t.iter_mut().enumerate() {
        let is_slice = decode_slice_coord(coord);
        let mut base = CubeState::new();
        let (mut sv, mut uv) = (8u8, 0u8);
        for (i, &slice_flag) in is_slice.iter().enumerate() {
            if slice_flag { base.ep[i] = sv; sv += 1; }
            else           { base.ep[i] = uv; uv += 1; }
        }
        for (mi, &mv) in PHASE1_MOVES.iter().enumerate() {
            let mut s = base; s.apply_move(mv);
            row[mi] = s.slice_coord() as u16;
        }
    }
    t
}

/// `cp_move[cp][mi]` → new corner-perm coord after Phase-2 move mi.
fn build_cp_move_table() -> Vec<[u32; PHASE2_MOVE_COUNT]> {
    let mut t = vec![[0u32; PHASE2_MOVE_COUNT]; CORNER_PERMUTATION_COUNT];
    for (coord, row) in t.iter_mut().enumerate() {
        let mut base = CubeState::new();
        base.cp = decode_permutation::<8>(coord);
        for (mi, &mv) in PHASE2_MOVES.iter().enumerate() {
            let mut s = base; s.apply_move(mv);
            row[mi] = s.corner_permutation_coord() as u32;
        }
    }
    t
}

/// `ud_edge_move[ud][mi]` → new UD-edge-perm coord after Phase-2 move mi.
fn build_ud_edge_move_table() -> Vec<[u32; PHASE2_MOVE_COUNT]> {
    let mut t = vec![[0u32; PHASE2_MOVE_COUNT]; UD_EDGE_PERMUTATION_COUNT];
    for (coord, row) in t.iter_mut().enumerate() {
        let mut base = CubeState::new();
        let ep8 = decode_permutation::<8>(coord);
        base.ep[..8].copy_from_slice(&ep8);
        // ep[8..12] = [8,9,10,11] from new() — valid domino slice layer
        for (mi, &mv) in PHASE2_MOVES.iter().enumerate() {
            let mut s = base; s.apply_move(mv);
            row[mi] = s.ud_edge_permutation_coord() as u32;
        }
    }
    t
}

/// `slice_ep_move[sep][mi]` → new slice-edge-perm coord after Phase-2 move mi.
fn build_slice_ep_move_table() -> Vec<[u8; PHASE2_MOVE_COUNT]> {
    let mut t = vec![[0u8; PHASE2_MOVE_COUNT]; SLICE_EDGE_PERMUTATION_COUNT];
    for (coord, row) in t.iter_mut().enumerate() {
        let mut base = CubeState::new();
        let ep4 = decode_permutation::<4>(coord);
        for (i, &val) in ep4.iter().enumerate() { base.ep[8 + i] = 8 + val; }
        for (mi, &mv) in PHASE2_MOVES.iter().enumerate() {
            let mut s = base; s.apply_move(mv);
            row[mi] = s.slice_edge_permutation_coord() as u8;
        }
    }
    t
}

// ---------- 5. Solver ----------

#[derive(Clone, Copy)]
struct AllowedMovesP1 {
    moves: [u8; 18],
    len: usize,
}

#[derive(Clone, Copy)]
struct AllowedMovesP2 {
    moves: [u8; 10],
    len: usize,
}

fn build_allowed_next_moves_p1() -> [AllowedMovesP1; 19] {
    let mut table = [AllowedMovesP1 { moves: [0; 18], len: 0 }; 19];
    for last_move in 0..=18 {
        let mut allowed = Vec::new();
        for (next_move, &nf) in PHASE1_MOVE_FACES.iter().enumerate() {
            let mut redundant = false;
            if last_move < 18 {
                let lf = PHASE1_MOVE_FACES[last_move] as usize;
                let nf = nf as usize;
                if lf == nf || (lf / 2 == nf / 2 && lf > nf) {
                    redundant = true;
                }
            }
            if !redundant {
                allowed.push(next_move as u8);
            }
        }
        let mut moves = [0u8; 18];
        for (i, &m) in allowed.iter().enumerate() {
            moves[i] = m;
        }
        table[last_move] = AllowedMovesP1 { moves, len: allowed.len() };
    }
    table
}

fn build_allowed_next_moves_p2() -> [AllowedMovesP2; 11] {
    let mut table = [AllowedMovesP2 { moves: [0; 10], len: 0 }; 11];
    for last_move in 0..=10 {
        let mut allowed = Vec::new();
        for (next_move, &nf) in PHASE2_MOVE_FACES.iter().enumerate() {
            let mut redundant = false;
            if last_move < 10 {
                let lf = PHASE2_MOVE_FACES[last_move] as usize;
                let nf = nf as usize;
                if lf == nf || (lf / 2 == nf / 2 && lf > nf) {
                    redundant = true;
                }
            }
            if !redundant {
                allowed.push(next_move as u8);
            }
        }
        let mut moves = [0u8; 10];
        for (i, &m) in allowed.iter().enumerate() {
            moves[i] = m;
        }
        table[last_move] = AllowedMovesP2 { moves, len: allowed.len() };
    }
    table
}

/// A phase-1 solution and the phase-2 coordinates it leads to.
struct Phase1Candidate {
    moves: Vec<Move>,
    cp: u32,
    ud: u32,
    sep: u8,
    /// Lower bound on the total solution length through this candidate.
    estimate: usize,
}

pub struct DominoSolver {
    // Pruning tables (heuristics)
    phase1_eo_slice_prune:  Vec<u8>,
    phase1_co_slice_prune:  Vec<u8>,
    phase2_ud_slice_ep_prune: Vec<u8>,
    /// Joint (cp × slice_ep) prune table — ~945 KB, replaces scalar corner prune.
    phase2_cp_sep_prune:      Vec<u8>,
    // Coordinate move tables – Phase 1 (all 18 moves)
    eo_move:    Vec<[u16; PHASE1_MOVE_COUNT]>,
    co_move:    Vec<[u16; PHASE1_MOVE_COUNT]>,
    slice_move: Vec<[u16; PHASE1_MOVE_COUNT]>,
    // Coordinate move tables – Phase 2 (10 restricted moves)
    cp_move:       Vec<[u32; PHASE2_MOVE_COUNT]>,
    ud_edge_move:  Vec<[u32; PHASE2_MOVE_COUNT]>,
    slice_ep_move: Vec<[u8;  PHASE2_MOVE_COUNT]>,

    // Precomputed allowed moves
    allowed_next_moves_p1: [AllowedMovesP1; 19],
    allowed_next_moves_p2: [AllowedMovesP2; 11],
}



#[derive(Debug, Default)]
pub struct SolveStats {
    pub phase1_depth: Option<usize>,
    pub phase1_solutions: usize,
    pub phase1_nodes: u64,
    pub phase1_pruned: u64,
    pub phase1_elapsed: Duration,
    pub phase2_attempts: usize,
    pub phase2_nodes: u64,
    pub phase2_elapsed: Duration,
    pub total_elapsed: Duration,
    pub timed_out: bool,
}

impl Default for DominoSolver {
    fn default() -> Self {
        Self::new()
    }
}

impl DominoSolver {
    /// Loads the tables from `pruning_tables.bin` in the working directory,
    /// or generates them and writes that file if it is missing or stale.
    pub fn new() -> Self {
        if let Some(solver) = std::fs::read(TABLE_CACHE_PATH)
            .ok()
            .and_then(|data| Self::try_from_bytes(&data))
        {
            return solver;
        }
        let solver = Self::generate();
        if let Err(e) = std::fs::write(TABLE_CACHE_PATH, solver.to_bytes()) {
            eprintln!("Warning: failed to save {TABLE_CACHE_PATH}: {e}");
        }
        solver
    }

    /// Builds every table from scratch, without touching the disk.
    pub fn generate() -> Self {
        let eo_move       = build_eo_move_table();
        let co_move       = build_co_move_table();
        let slice_move    = build_slice_move_table();
        let cp_move       = build_cp_move_table();
        let ud_edge_move  = build_ud_edge_move_table();
        let slice_ep_move = build_slice_ep_move_table();
        let solved_slice = SOLVED_SLICE_COORD as usize;
        Self {
            phase1_eo_slice_prune:    build_prune_table(&eo_move, &slice_move, solved_slice),
            phase1_co_slice_prune:    build_prune_table(&co_move, &slice_move, solved_slice),
            phase2_ud_slice_ep_prune: build_prune_table(&ud_edge_move, &slice_ep_move, 0),
            phase2_cp_sep_prune:      build_prune_table(&cp_move, &slice_ep_move, 0),
            eo_move, co_move, slice_move, cp_move, ud_edge_move, slice_ep_move,
            allowed_next_moves_p1: build_allowed_next_moves_p1(),
            allowed_next_moves_p2: build_allowed_next_moves_p2(),
        }
    }

    /// Like [`Self::try_from_bytes`], but panics if the data is invalid.
    pub fn new_from_bytes(data: &[u8]) -> Self {
        Self::try_from_bytes(data).expect("invalid table data: signature or size mismatch")
    }

    // ---- Table (de)serialization ----

    /// Loads tables produced by [`Self::to_bytes`]. Returns `None` on a signature or size mismatch.
    pub fn try_from_bytes(data: &[u8]) -> Option<Self> {
        let prune_sz = EDGE_ORIENTATION_COUNT * SLICE_COMBINATION_COUNT
            + CORNER_ORIENTATION_COUNT * SLICE_COMBINATION_COUNT
            + PHASE2_UD_SLICE_EP_SIZE
            + PHASE2_CP_SEP_SIZE;
        let move_sz =
            EDGE_ORIENTATION_COUNT   * PHASE1_MOVE_COUNT * 2
            + CORNER_ORIENTATION_COUNT * PHASE1_MOVE_COUNT * 2
            + SLICE_COMBINATION_COUNT  * PHASE1_MOVE_COUNT * 2
            + CORNER_PERMUTATION_COUNT * PHASE2_MOVE_COUNT * 4
            + UD_EDGE_PERMUTATION_COUNT * PHASE2_MOVE_COUNT * 4
            + SLICE_EDGE_PERMUTATION_COUNT * PHASE2_MOVE_COUNT;
        let expected = TABLE_MAGIC.len() + prune_sz + move_sz;

        if data.len() != expected || &data[..TABLE_MAGIC.len()] != TABLE_MAGIC {
            return None;
        }

        let mut off = TABLE_MAGIC.len();

        let mut read_prune = |n: usize| {
            let table = data[off..off + n].to_vec();
            off += n;
            table
        };
        let phase1_eo_slice_prune = read_prune(EDGE_ORIENTATION_COUNT * SLICE_COMBINATION_COUNT);
        let phase1_co_slice_prune = read_prune(CORNER_ORIENTATION_COUNT * SLICE_COMBINATION_COUNT);
        let phase2_ud_slice_ep_prune = read_prune(PHASE2_UD_SLICE_EP_SIZE);
        let phase2_cp_sep_prune = read_prune(PHASE2_CP_SEP_SIZE);

        // Struct fields are evaluated in the order written, which is the file order.
        Some(Self {
            phase1_eo_slice_prune,
            phase1_co_slice_prune,
            phase2_ud_slice_ep_prune,
            phase2_cp_sep_prune,
            eo_move:      read_u16_table(data, &mut off, EDGE_ORIENTATION_COUNT),
            co_move:      read_u16_table(data, &mut off, CORNER_ORIENTATION_COUNT),
            slice_move:   read_u16_table(data, &mut off, SLICE_COMBINATION_COUNT),
            cp_move:      read_u32_table(data, &mut off, CORNER_PERMUTATION_COUNT),
            ud_edge_move: read_u32_table(data, &mut off, UD_EDGE_PERMUTATION_COUNT),
            slice_ep_move: data[off..]
                .chunks_exact(PHASE2_MOVE_COUNT)
                .map(|row| row.try_into().unwrap())
                .collect(),
            allowed_next_moves_p1: build_allowed_next_moves_p1(),
            allowed_next_moves_p2: build_allowed_next_moves_p2(),
        })
    }

    /// Serializes the tables in the format of `pruning_tables.bin`.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(TABLE_MAGIC);
        data.extend_from_slice(&self.phase1_eo_slice_prune);
        data.extend_from_slice(&self.phase1_co_slice_prune);
        data.extend_from_slice(&self.phase2_ud_slice_ep_prune);
        data.extend_from_slice(&self.phase2_cp_sep_prune);
        write_u16_table(&mut data, &self.eo_move);
        write_u16_table(&mut data, &self.co_move);
        write_u16_table(&mut data, &self.slice_move);
        write_u32_table(&mut data, &self.cp_move);
        write_u32_table(&mut data, &self.ud_edge_move);
        for row in &self.slice_ep_move { data.extend_from_slice(row); }
        data
    }

    // ---- Heuristics (coord-based, no CubeState) ----

    #[inline]
    fn phase1_heuristic(&self, eo: u16, co: u16, slice: u16) -> usize {
        let eo_d = self.phase1_eo_slice_prune[eo as usize * SLICE_COMBINATION_COUNT + slice as usize];
        let co_d = self.phase1_co_slice_prune[co as usize * SLICE_COMBINATION_COUNT + slice as usize];
        eo_d.max(co_d) as usize
    }

    #[inline]
    fn phase2_heuristic(&self, cp: u32, ud: u32, sep: u8) -> usize {
        let edge_h  = self.phase2_ud_slice_ep_prune[
            ud as usize * SLICE_EDGE_PERMUTATION_COUNT + sep as usize];
        let corner_h = self.phase2_cp_sep_prune[
            cp as usize * SLICE_EDGE_PERMUTATION_COUNT + sep as usize];
        edge_h.max(corner_h) as usize
    }

    // ---- Public solve API ----

    /// Returns a short (not necessarily optimal) solution, or `None` if the state is unsolvable.
    pub fn solve(&self, s: &CubeState) -> Option<Vec<Move>> { self.solve_profiled(s).0 }

    pub fn solve_profiled(&self, s: &CubeState) -> (Option<Vec<Move>>, SolveStats) {
        self.solve_profiled_with_time_limit(s, None)
    }

    /// As [`Self::solve_profiled`], but gives up once `limit` has elapsed. The first solution
    /// found is already the best this search can produce, so a timeout yields `None`.
    pub fn solve_profiled_with_time_limit(
        &self, start: &CubeState, limit: Option<Duration>,
    ) -> (Option<Vec<Move>>, SolveStats) {
        let t0 = Instant::now();
        let mut stats = SolveStats::default();
        if !start.is_solvable() { return (None, stats); }

        let candidates = self.phase1_candidates(start, &mut stats, t0, limit);
        stats.phase1_elapsed = t0.elapsed();
        let solution = self.finish_shortest(&candidates, &mut stats, t0, limit);
        stats.total_elapsed = t0.elapsed();
        stats.phase2_elapsed = stats.total_elapsed.saturating_sub(stats.phase1_elapsed);
        (solution, stats)
    }

    /// Every way into the phase-2 subgroup at the minimum phase-1 depth, plus
    /// `PHASE1_EXTRA_OPTIMIZATION_DEPTH` levels, most promising first.
    fn phase1_candidates(
        &self, start: &CubeState, stats: &mut SolveStats, t0: Instant, limit: Option<Duration>,
    ) -> Vec<Phase1Candidate> {
        let eo    = start.edge_orientation_coord() as u16;
        let co    = start.corner_orientation_coord() as u16;
        let slice = start.slice_coord() as u16;

        let mut sols: Vec<Vec<usize>> = Vec::new();
        let mut deepest = MAX_PHASE1_DEPTH;
        let mut depth = 0;
        while depth <= deepest && !stats.timed_out {
            self.search_phase1(
                eo, co, slice, depth, 0, &mut Vec::new(), &mut sols, stats, t0, limit, 18,
            );
            if stats.phase1_depth.is_none() && !sols.is_empty() {
                stats.phase1_depth = Some(depth);
                deepest = (depth + PHASE1_EXTRA_OPTIMIZATION_DEPTH).min(MAX_PHASE1_DEPTH);
            }
            depth += 1;
        }
        stats.phase1_solutions = sols.len();

        let mut candidates: Vec<Phase1Candidate> = sols.into_iter().map(|path| {
            let moves: Vec<Move> = path.iter().map(|&i| PHASE1_MOVES[i]).collect();
            let domino = start.apply_moves(&moves);
            let cp  = domino.corner_permutation_coord() as u32;
            let ud  = domino.ud_edge_permutation_coord() as u32;
            let sep = domino.slice_edge_permutation_coord() as u8;
            let estimate = moves.len() + self.phase2_heuristic(cp, ud, sep);
            Phase1Candidate { moves, cp, ud, sep, estimate }
        }).collect();
        candidates.sort_by_key(|c| c.estimate);
        candidates
    }

    /// Tries each total length in turn across all candidates, so no candidate is ever
    /// searched deeper than the length of the solution that is returned.
    fn finish_shortest(
        &self, candidates: &[Phase1Candidate],
        stats: &mut SolveStats, t0: Instant, limit: Option<Duration>,
    ) -> Option<Vec<Move>> {
        let shortest = candidates.first()?.estimate;
        for total in shortest..=MAX_PHASE1_DEPTH + MAX_PHASE2_DEPTH {
            for c in candidates.iter().take_while(|c| c.estimate <= total) {
                let depth = total - c.moves.len();
                if depth > MAX_PHASE2_DEPTH { continue; }
                stats.phase2_attempts += 1;
                let mut path = Vec::new();
                if self.do_phase2(c.cp, c.ud, c.sep, depth, 0, &mut path, stats, t0, limit, 10) {
                    let mut solution = c.moves.clone();
                    solution.extend(path.iter().map(|&i| PHASE2_MOVES[i]));
                    return Some(solution);
                }
                if stats.timed_out { return None; }
            }
        }
        None
    }

    // ---- Phase 1 IDA* — operates purely on (eo, co, slice) coordinates ----

    #[allow(clippy::too_many_arguments)]
    fn search_phase1(
        &self, eo: u16, co: u16, slice: u16,
        max_d: usize, d: usize,
        path: &mut Vec<usize>, sols: &mut Vec<Vec<usize>>,
        stats: &mut SolveStats, t0: Instant, limit: Option<Duration>,
        last_move: usize,
    ) {
        stats.phase1_nodes += 1;
        if should_stop_search(stats, t0, limit) { return; }

        let h = self.phase1_heuristic(eo, co, slice);
        if d + h > max_d { stats.phase1_pruned += 1; return; }

        if d == max_d {
            // The heuristic is 0 here, which only happens inside the phase-2 subgroup.
            // Skip paths ending in a phase-2 move: a shorter path was already there,
            // and phase 2 covers the extra move.
            let ends_in_phase2_move = d > 0 && (last_move < 6 || last_move % 3 == 1);
            if !ends_in_phase2_move { sols.push(path.clone()); }
            return;
        }

        let allowed = &self.allowed_next_moves_p1[last_move];
        for &mi in &allowed.moves[..allowed.len] {
            let mi = mi as usize;
            if stats.timed_out { return; }
            let neo   = self.eo_move[eo as usize][mi];
            let nco   = self.co_move[co as usize][mi];
            let nsl   = self.slice_move[slice as usize][mi];
            path.push(mi);
            self.search_phase1(neo, nco, nsl, max_d, d + 1, path, sols, stats, t0, limit, mi);
            path.pop();
        }
    }

    // ---- Phase 2 IDA* — operates purely on (cp, ud, sep) coordinates ----

    #[allow(clippy::too_many_arguments)]
    fn do_phase2(
        &self, cp: u32, ud: u32, sep: u8,
        max_d: usize, d: usize,
        path: &mut Vec<usize>, stats: &mut SolveStats, t0: Instant, limit: Option<Duration>,
        last_move: usize,
    ) -> bool {
        stats.phase2_nodes += 1;
        if should_stop_search(stats, t0, limit) { return false; }
        let h = self.phase2_heuristic(cp, ud, sep);
        if d + h > max_d { return false; }
        if d == max_d { return cp == 0 && ud == 0 && sep == 0; }

        let allowed = &self.allowed_next_moves_p2[last_move];
        for &mi in &allowed.moves[..allowed.len] {
            let mi = mi as usize;
            if stats.timed_out { return false; }
            let ncp  = self.cp_move[cp as usize][mi];
            let nud  = self.ud_edge_move[ud as usize][mi];
            let nsep = self.slice_ep_move[sep as usize][mi];
            path.push(mi);
            if self.do_phase2(ncp, nud, nsep, max_d, d + 1, path, stats, t0, limit, mi) { return true; }
            path.pop();
        }
        false
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub struct WasmSolver {
    solver: DominoSolver,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl WasmSolver {
    /// Create a new solver instance by loading precomputed pruning tables from the provided byte slice.
    #[wasm_bindgen(constructor)]
    pub fn new_with_bytes(data: &[u8]) -> Result<WasmSolver, String> {
        DominoSolver::try_from_bytes(data)
            .map(|solver| WasmSolver { solver })
            .ok_or_else(|| "Failed to load tables from bytes: signature or size mismatch".to_string())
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
        Self::new_with_bytes(include_bytes!("../pruning_tables.bin"))
    }
}

// ---------- 6. Table I/O helpers ----------

fn write_u16_table<const N: usize>(buf: &mut Vec<u8>, t: &[[u16; N]]) {
    for row in t { for &v in row { buf.extend_from_slice(&v.to_le_bytes()); } }
}
fn write_u32_table<const N: usize>(buf: &mut Vec<u8>, t: &[[u32; N]]) {
    for row in t { for &v in row { buf.extend_from_slice(&v.to_le_bytes()); } }
}
fn read_u16_table<const K: usize>(data: &[u8], off: &mut usize, rows: usize) -> Vec<[u16; K]> {
    let mut t = vec![[0u16; K]; rows];
    for row in &mut t {
        for v in row.iter_mut() {
            *v = u16::from_le_bytes(data[*off..*off+2].try_into().unwrap());
            *off += 2;
        }
    }
    t
}
fn read_u32_table<const K: usize>(data: &[u8], off: &mut usize, rows: usize) -> Vec<[u32; K]> {
    let mut t = vec![[0u32; K]; rows];
    for row in &mut t {
        for v in row.iter_mut() {
            *v = u32::from_le_bytes(data[*off..*off+4].try_into().unwrap());
            *off += 4;
        }
    }
    t
}

// ---------- 7. Pruning-table BFS ----------

/// Exact distance to the goal `(0, goal_b)` for every pair of coordinates, by BFS over
/// their move tables. The entry for `(a, b)` is at `a * b_move.len() + b`.
fn build_prune_table<A, B, const M: usize>(
    a_move: &[[A; M]], b_move: &[[B; M]], goal_b: usize,
) -> Vec<u8>
where
    A: Copy + TryInto<usize>,
    B: Copy + TryInto<usize>,
{
    fn index<T: TryInto<usize>>(v: T) -> usize {
        v.try_into().ok().expect("coordinate fits in usize")
    }
    let width = b_move.len();
    let mut table = vec![PRUNE_UNKNOWN; a_move.len() * width];
    let mut queue = VecDeque::from([goal_b]);
    table[goal_b] = 0;
    while let Some(key) = queue.pop_front() {
        let (a, b) = (key / width, key % width);
        for (&na, &nb) in a_move[a].iter().zip(&b_move[b]) {
            let next = index(na) * width + index(nb);
            if table[next] == PRUNE_UNKNOWN {
                table[next] = table[key] + 1;
                queue.push_back(next);
            }
        }
    }
    table
}

// ---------- 8. Utilities ----------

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


fn should_stop_search(stats: &mut SolveStats, t0: Instant, limit: Option<Duration>) -> bool {
    if stats.timed_out { return true; }
    if let Some(lim) = limit {
        let nodes = stats.phase1_nodes + stats.phase2_nodes;
        if nodes.is_multiple_of(4096) && t0.elapsed() >= lim { stats.timed_out = true; return true; }
    }
    false
}

// ---------- 9. BASE_MOVES ----------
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
