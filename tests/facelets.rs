use wasm_rubiks_solver::{CubeState, PHASE1_MOVES};

const SOLVED: &str = "UUUUUUUUURRRRRRRRRFFFFFFFFFDDDDDDDDDLLLLLLLLLBBBBBBBBB";

type Vec3 = [i32; 3];

/// Position and outward normal of each sticker, with x right, y up and z towards the viewer.
fn sticker(index: usize) -> (Vec3, Vec3) {
    let (r, c) = ((index % 9 / 3) as i32, (index % 3) as i32);
    match index / 9 {
        0 => ([c - 1, 1, r - 1], [0, 1, 0]),   // U
        1 => ([1, 1 - r, 1 - c], [1, 0, 0]),   // R
        2 => ([c - 1, 1 - r, 1], [0, 0, 1]),   // F
        3 => ([c - 1, -1, 1 - r], [0, -1, 0]), // D
        4 => ([-1, 1 - r, c - 1], [-1, 0, 0]), // L
        _ => ([1 - c, 1 - r, -1], [0, 0, -1]), // B
    }
}

fn dot(a: Vec3, b: Vec3) -> i32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Quarter turn clockwise as seen looking at the face with normal `n`.
fn rotate(v: Vec3, n: Vec3) -> Vec3 {
    let cross = [
        n[1] * v[2] - n[2] * v[1],
        n[2] * v[0] - n[0] * v[2],
        n[0] * v[1] - n[1] * v[0],
    ];
    std::array::from_fn(|i| n[i] * dot(n, v) - cross[i])
}

fn turn(stickers: &[char], n: Vec3) -> Vec<char> {
    let mut next = stickers.to_vec();
    for (from, &colour) in stickers.iter().enumerate() {
        let (position, normal) = sticker(from);
        if dot(position, n) == 1 {
            let target = (rotate(position, n), rotate(normal, n));
            next[(0..54).find(|&to| sticker(to) == target).unwrap()] = colour;
        }
    }
    next
}

/// Checks turns and facelet numbering against geometry that shares no code with the solver.
#[test]
fn facelets_match_a_3d_model() {
    let mut x = 0xC0FFEEu64;
    for _ in 0..50 {
        let mut cube = CubeState::new();
        let mut model: Vec<char> = SOLVED.chars().collect();
        for _ in 0..30 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let m = PHASE1_MOVES[(x >> 20) as usize % PHASE1_MOVES.len()];
            let normal = match &m.to_str()[..1] {
                "U" => [0, 1, 0],
                "D" => [0, -1, 0],
                "R" => [1, 0, 0],
                "L" => [-1, 0, 0],
                "F" => [0, 0, 1],
                _ => [0, 0, -1],
            };
            for _ in 0..m as u8 % 3 + 1 {
                model = turn(&model, normal);
            }
            cube.apply_move(m);
            let expected: String = model.iter().collect();
            assert_eq!(cube.to_facelets(), expected, "after {m:?}");
            assert!(CubeState::from_facelets(&expected) == Ok(cube));
        }
    }
}

fn error_after_swapping(pairs: &[(usize, usize)]) -> String {
    let mut stickers: Vec<char> = SOLVED.chars().collect();
    for &(a, b) in pairs {
        stickers.swap(a, b);
    }
    CubeState::from_facelets(&stickers.iter().collect::<String>()).err().expect("invalid cube")
}

#[test]
fn bad_facelets_get_a_specific_error() {
    let error = |s: &str| CubeState::from_facelets(s).err().expect("invalid cube");
    assert!(error("").contains("got 0"));
    assert!(error(&SOLVED[1..]).contains("got 53"));
    assert!(error(&SOLVED.replace('U', "é")).contains("'é' is not a face"));
    assert!(error(&SOLVED.replacen('U', "R", 1)).contains("U appears 8 times"));

    assert!(error_after_swapping(&[(4, 13)]).contains("centre of the U face"));
    assert!(error_after_swapping(&[(8, 9), (9, 20)]).contains("corner is twisted"));
    assert!(error_after_swapping(&[(7, 19)]).contains("edge is flipped"));
    assert!(error_after_swapping(&[(19, 10)]).contains("two pieces are swapped"));
    // Mirrored corner: the right three colours in the wrong rotational order.
    assert!(error_after_swapping(&[(9, 20)]).contains("U-R-F corner has colours no real corner has"));
    assert!(error_after_swapping(&[(7, 34)]).contains("same piece"));
}
