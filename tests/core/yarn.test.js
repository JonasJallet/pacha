import {assert, test} from './harness.js';
import {YARN, roll} from '../../core/yarn.js';

const SCALE = 0.5;
const RADIUS = YARN.radius * SCALE;
const FLAT = {floors: [{left: 0, right: 2000, ground: 0, top: 700}], left: 0, right: 2000, scale: SCALE};
const STEPPED = {
    floors: [{left: 0, right: 1000, ground: 0, top: 700}, {left: 1000, right: 2000, ground: 48, top: 748}],
    left: 0, right: 2000, scale: SCALE,
};
const groundAt = (terrain, x) => (terrain.floors.find(floor => x < floor.right) ?? terrain.floors[terrain.floors.length - 1]).ground;

function random(seed) {
    let state = seed >>> 0;
    return () => {
        state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
        return state / 4294967296;
    };
}

test('a ball rolls the given distance and slows down to a stop', () => {
    const {path, end} = roll({x: 500, y: 0}, {distance: 300, direction: 1}, FLAT);
    assert.deepEqual(path[0], [0, 500, 0], 'it starts where it is');
    assert.ok(Math.abs(end.x - 500) >= 295 && Math.abs(end.x - 500) <= 305, `distance ${end.x - 500}`);
    assert.equal(end.x, path[path.length - 1][1]);
    const steps = path.slice(1).map((point, index) => point[1] - path[index][1]);
    for (let index = 1; index < steps.length; index++)
        assert.ok(steps[index] <= steps[index - 1] + 1e-9, `step ${index}: ${steps[index]} after ${steps[index - 1]}`);
    assert.ok(steps[steps.length - 1] < 1, `last step ${steps[steps.length - 1]}`);
    for (let index = 1; index < path.length - 1; index++)
        assert.equal(path[index][0] - path[index - 1][0], YARN.stepMs);
});

test('it rolls to the left as well', () => {
    const {end} = roll({x: 1500, y: 0}, {distance: 200, direction: -1}, FLAT);
    assert.ok(Math.abs(end.x - 1300) <= 5, `end ${end.x}`);
});

test('it bounces off the outer edges and stays inside', () => {
    const {path, end} = roll({x: 1950, y: 0}, {distance: 400, direction: 1}, FLAT);
    for (const [, x] of path)
        assert.ok(x >= FLAT.left + RADIUS && x <= FLAT.right - RADIUS, `x ${x}`);
    assert.ok(path.some(([, x]) => x === FLAT.right - RADIUS || x > 1980), 'it reaches the edge');
    assert.ok(end.x < 1950, `it comes back: ${end.x}`);
});

test('it bounces back from the step of a higher screen', () => {
    const {path, end} = roll({x: 900, y: 0}, {distance: 400, direction: 1}, STEPPED);
    for (const [, x, y] of path) {
        if (y < 48)
            assert.ok(x + RADIUS <= 1000 + 1e-9, `${x} with its bottom at ${y}`);
    }
    assert.ok(end.x < 1000 - RADIUS + 1e-9 && end.y === 0, `end ${JSON.stringify(end)}`);
});

test('it falls from the step of a lower screen, then rolls on', () => {
    const {path, end} = roll({x: 1100, y: 48}, {distance: 400, direction: -1}, STEPPED);
    assert.ok(path.some(([, x, y]) => y === 0 && x < 1000), 'it lands on the lower floor');
    assert.ok(path.every(([, , y]) => y >= 0), 'never under the floor');
    assert.ok(path.some(([, x, y]) => y > 0 && y < 48 && x < 1000), 'it falls rather than teleports');
    assert.equal(end.y, 0);
    assert.ok(end.x < 1000);
});

test('a lifted ball follows an arc and lands on its floor', () => {
    const {path, end} = roll({x: 600, y: 0}, {distance: 250, direction: 1, lift: 500}, FLAT);
    const top = Math.max(...path.map(([, , y]) => y));
    assert.ok(top > 20, `it rises: ${top}`);
    const peak = path.findIndex(([, , y]) => y === top);
    assert.ok(peak > 0 && peak < path.length - 1, 'then comes down');
    assert.equal(end.y, groundAt(FLAT, end.x));
    assert.ok(Math.abs(end.x - 600) <= 255, `the lift does not carry it further: ${end.x - 600}`);
});

test('a ball outside the terrain starts back inside it', () => {
    const {path} = roll({x: -50, y: 0}, {distance: 150, direction: -1}, FLAT);
    assert.equal(path[0][1], FLAT.left + RADIUS);
    assert.ok(path.every(([, x]) => x >= FLAT.left + RADIUS));
});

test('random rolls never leave the terrain', () => {
    const draw = random(11);
    for (let attempt = 0; attempt < 500; attempt++) {
        const x = RADIUS + draw() * (2000 - 2 * RADIUS);
        const from = {x, y: groundAt(STEPPED, x)};
        const push = {
            distance: YARN.rollMin + draw() * (YARN.rollMax - YARN.rollMin),
            direction: draw() < 0.5 ? -1 : 1,
            lift: draw() < 0.3 ? draw() * 600 : 0,
        };
        const {path, end} = roll(from, push, STEPPED);
        for (const [ms, px, py] of path) {
            const where = `attempt ${attempt} at ${ms} ms: (${px}, ${py})`;
            assert.ok(px >= RADIUS && px <= 2000 - RADIUS, where);
            assert.ok(py >= groundAt(STEPPED, px), where);
        }
        assert.equal(end.y, groundAt(STEPPED, end.x), `attempt ${attempt} rests on its floor`);
        assert.ok(path[path.length - 1][0] < 20000, `attempt ${attempt} stops`);
    }
});
