// Runs the solver off the main thread so a slow solve never freezes the page.
import init, { WasmSolver } from './pkg/wasm_rubiks_solver.js';

let solver = null;

self.onmessage = ({ data: scramble }) => {
    try {
        const t0 = performance.now();
        const solution = solver.solve(scramble);
        self.postMessage({ type: 'result', solution, duration: performance.now() - t0 });
    } catch (err) {
        self.postMessage({ type: 'error', message: String(err) });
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
