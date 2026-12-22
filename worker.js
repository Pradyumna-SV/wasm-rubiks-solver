// Runs the solver off the main thread so a slow solve never freezes the page.
import init, { WasmSolver } from './pkg/wasm_rubiks_solver.js';

let solver = null;

// Takes { scramble } or { facelets }; see WasmSolver for the formats.
self.onmessage = ({ data: { scramble, facelets } }) => {
    try {
        const t0 = performance.now();
        const solution = facelets === undefined ? solver.solve(scramble) : solver.solve_facelets(facelets);
        self.postMessage({ type: 'result', solution, duration: performance.now() - t0 });
    } catch (err) {
        // The solver throws plain strings for cubes it rejects; anything else is a real failure.
        self.postMessage({ type: typeof err === 'string' ? 'invalid' : 'error', message: String(err) });
    }
};

try {
    await init();
    const t0 = performance.now();
    solver = WasmSolver.new_embedded();
    self.postMessage({ type: 'ready', initTime: performance.now() - t0 });
} catch (err) {
    self.postMessage({ type: 'error', message: String(err) });
}
