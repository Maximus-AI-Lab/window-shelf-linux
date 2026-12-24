// gjs -m tests/motion.js: the spring against the promises of the Windows one.
import {Spring, travel, tune, COLORS} from '../extension/motion.js';
let bad = 0;
const ok = (value, name) => { if (!value) { bad++; print(`FAIL ${name}`); } };
for (const style of ['smooth', 'snappy', 'bounce']) {
    const ends = [60, 165, 240].map(hz => {
        const s = new Spring(0); s.target = 1; let peak = 0;
        for (let i = 0; i < hz * 0.1; i++) { s.step(1 / hz, ...tune(200, style)); peak = Math.max(peak, s.value); }
        return s.value;
    });
    ok(Math.max(...ends) - Math.min(...ends) < 0.03, `${style} depends on the refresh rate: ${ends}`);
    const s = new Spring(0); s.target = 1; let peak = 0;
    for (let i = 0; i < 100; i++) { s.step(0.01, ...tune(200, style)); peak = Math.max(peak, s.value); }
    ok(s.settled(0.001, 0.02), `${style} does not settle`); ok(style === 'bounce' ? peak > 1.01 && peak < 1.1 : peak <= 1.0001, `${style} peak ${peak}`);
    const before = new Spring(0); before.target = 1; before.step(0.05, ...tune(200, style)); const at = before.value; before.target = 0; before.step(0.0001, ...tune(200, style));
    ok(Math.abs(before.value - at) < 0.01, `${style} jumps when it turns around`);
}
const m = {x: 100, y: 50, width: 1000, height: 800}, f = {x: 300, y: 200, width: 400, height: 300}, b = {x: 290, y: 190, width: 420, height: 320};
ok(`${travel('left', m, f, b, 0)}` === '-610,0', 'left'); ok(`${travel('right', m, f, b, 20)}` === '780,0', 'right strip');
ok(`${travel('top', m, f, b, 10)}` === '0,-440', 'top strip'); ok(`${travel('bottom', m, f, b, 0)}` === '0,660', 'bottom');
ok(Object.keys(COLORS).length === 13, 'colors');
print(bad ? `${bad} failed` : 'motion: all passed');
if (bad) imports.system.exit(1);
