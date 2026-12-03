import {assert, test} from './harness.js';
import {A, B, C, SETTINGS, T0, advance, bubbles, hook, newEngine, record} from './fixtures.js';

const R1 = T0 + 3 * 3600000;
const R2 = R1 + 5 * 3600000;
const WEEK = T0 + 3 * 24 * 3600000;

function status(sessionId, fields = {}) {
    return {sessionId, sessionName: null, contextPct: null, fiveHour: null, sevenDay: null, cost: null, ...fields};
}

function fiveHour(pct, resetsAt = R1) {
    return {fiveHour: {pct, resetsAt}};
}

test('the first quota reading is the starting point, without a bubble', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    assert.equal(bubbles(advance(engine, T0 + 10000)).length, 0);
    assert.equal(engine.view(T0 + 10000).quota.fiveHour.pct, 80);
});

test('crossing a quota step produces a bubble, only once', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(40)), T0);
    engine.statusInfo(status(A, fiveHour(51)), T0 + 1000);
    const first = bubbles(advance(engine, T0 + 20000));
    assert.deepEqual(first.map(b => b.kind), ['quota5h']);
    assert.match(first[0].lines[0], /51 %/);
    engine.statusInfo(status(A, fiveHour(52)), T0 + 30000);
    assert.equal(bubbles(advance(engine, T0 + 60000)).length, 0);
    engine.statusInfo(status(A, fiveHour(76)), T0 + 70000);
    assert.equal(bubbles(advance(engine, T0 + 90000)).length, 1);
});

test('the high quota threshold gives an alert bubble', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    engine.statusInfo(status(A, fiveHour(91)), T0 + 1000);
    assert.deepEqual(bubbles(advance(engine, T0 + 20000)).map(b => b.kind), ['quota5hHigh']);
});

test('a new quota window rearms the steps without a bubble', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    engine.statusInfo(status(A, fiveHour(10, R2)), R1 + 60000);
    assert.equal(bubbles(advance(engine, R1 + 120000)).length, 0);
    engine.statusInfo(status(A, fiveHour(55, R2)), R1 + 180000);
    assert.deepEqual(bubbles(advance(engine, R1 + 240000)).map(b => b.kind), ['quota5h']);
});

test('for the same window, the quota kept is the highest among the sessions', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(20)), T0);
    engine.statusInfo(status(B, fiveHour(35)), T0 + 100);
    engine.statusInfo(status(A, fiveHour(25)), T0 + 200);
    assert.equal(engine.view(T0 + 300).quota.fiveHour.pct, 35);
});

test('the stale reading of an idle session does not move the window back', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(10, R2)), R1 + 60000);
    engine.statusInfo(status(B, fiveHour(95, R1)), R1 + 61000);
    assert.equal(engine.view(R1 + 62000).quota.fiveHour.pct, 10);
});

test('after the reset time, the quota shown is marked stale', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(40)), T0);
    assert.equal(engine.view(T0 + 1000).quota.fiveHour.stale, false);
    assert.equal(engine.view(R1 + 1000).quota.fiveHour.stale, true);
});

test('when a high quota resets, the cat says so at the reset time', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    engine.statusInfo(status(A, fiveHour(92)), T0 + 1000);
    advance(engine, T0 + 60000);
    const shown = bubbles(advance(engine, R1 + 5000));
    assert.deepEqual(shown.map(b => b.kind), ['quotaBack']);
});

test('a stop on a reached quota also announces the quota reset', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(60)), T0);
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit'}), T0 + 1000);
    const shown = bubbles(advance(engine, R1 + 5000)).map(b => b.kind);
    assert.ok(shown.includes('quotaBack'), shown.join(','));
});

test('the 7-day quota has its own steps', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, {sevenDay: {pct: 70, resetsAt: WEEK}}), T0);
    engine.statusInfo(status(A, {sevenDay: {pct: 76, resetsAt: WEEK}}), T0 + 1000);
    assert.deepEqual(bubbles(advance(engine, T0 + 20000)).map(b => b.kind), ['quota7d']);
});

test('context crossing a step produces a bubble for the session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo(status(A, {contextPct: 60}), T0);
    engine.statusInfo(status(A, {contextPct: 72.4}), T0 + 1000);
    const shown = bubbles(advance(engine, T0 + 20000));
    assert.deepEqual(shown.map(b => b.kind), ['context']);
    assert.equal(shown[0].sessionId, A);
    assert.match(shown[0].lines[0], /72 %/);
});

test('the high context threshold advises a summary', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo(status(A, {contextPct: 80}), T0);
    engine.statusInfo(status(A, {contextPct: 96}), T0 + 1000);
    assert.deepEqual(bubbles(advance(engine, T0 + 20000)).map(b => b.kind), ['contextHigh']);
});

test('after a compaction, the context steps are rearmed', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo(status(A, {contextPct: 60}), T0);
    engine.statusInfo(status(A, {contextPct: 72}), T0 + 1000);
    advance(engine, T0 + 20000);
    engine.statusInfo(status(A, {contextPct: 20}), T0 + 30000);
    engine.statusInfo(status(A, {contextPct: 71}), T0 + 40000);
    assert.equal(bubbles(advance(engine, T0 + 60000)).length, 1);
});

test('the context of a session unknown to the cat is ignored', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, {contextPct: 60}), T0);
    engine.statusInfo(status(A, {contextPct: 99}), T0 + 1000);
    assert.equal(bubbles(advance(engine, T0 + 20000)).length, 0);
});

test('a suspended session is announced once', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'stopped', startTime: '1000', ppid: 1}, T0 + 100);
    assert.deepEqual(bubbles(advance(engine, T0 + 20000)).map(b => b.kind), ['suspended']);
    engine.processInfo(111, {state: 'stopped', startTime: '1000', ppid: 1}, T0 + 30000);
    assert.equal(bubbles(advance(engine, T0 + 60000)).length, 0);
});

test('an idle session is reported when it crosses the threshold', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0}), T0);
    assert.equal(bubbles(advance(engine, T0 + SETTINGS.forgottenMs - 1000)).length, 0);
    const shown = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + 5000));
    assert.deepEqual(shown.map(b => b.kind), ['forgotten']);
    assert.match(shown[0].lines[0], /6 h/);
});

test('several idle sessions give a single bubble', () => {
    const engine = newEngine();
    for (const [id, pid] of [[A, 111], [B, 222], [C, 333]])
        engine.registryRecord(record(id, pid, {status: 'idle', statusUpdatedAt: T0}), T0);
    const shown = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + 5000));
    assert.deepEqual(shown.map(b => b.kind), ['forgottenMany']);
    assert.match(shown[0].lines[0], /^3 sessions/);
});

test('a session already idle for a long time at the first reading is reported only once', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 8 * 3600000}), T0);
    assert.deepEqual(bubbles(advance(engine, T0 + 10000)).map(b => b.kind), ['forgotten']);
    assert.equal(bubbles(advance(engine, T0 + 5 * 3600000)).length, 0);
});

test('two idle session bubbles are spaced by the set delay', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0}), T0);
    engine.registryRecord(record(B, 222, {status: 'idle', statusUpdatedAt: T0 + 600000}), T0 + 600000);
    const first = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + 5000));
    assert.equal(first.length, 1);
    const early = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + 700000));
    assert.equal(early.length, 0);
    const later = bubbles(advance(engine, T0 + SETTINGS.forgottenMs + SETTINGS.forgottenGapMs + 10000));
    assert.equal(later.length, 1);
});

test('the quota reset is announced only once, even if old readings come back', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(80)), T0);
    engine.statusInfo(status(A, fiveHour(92)), T0 + 1000);
    advance(engine, T0 + 60000);
    assert.deepEqual(bubbles(advance(engine, R1 + 5000)).map(b => b.kind), ['quotaBack']);
    engine.statusInfo(status(A, fiveHour(92)), R1 + 60000);
    engine.statusInfo(status(B, fiveHour(95)), R1 + 120000);
    assert.equal(bubbles(advance(engine, R1 + 600000)).length, 0);
});

test('a stop on a reached quota does not announce the reset of a window already past', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(60)), T0);
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit'}), R1 + 60000);
    const kinds = bubbles(advance(engine, R1 + 120000)).map(b => b.kind);
    assert.ok(!kinds.includes('quotaBack'), kinds.join(','));
});

test('after a quota stop, the reset is announced at the time given by the next reading', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, fiveHour(60)), T0);
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit'}), R1 + 60000);
    engine.statusInfo(status(A, fiveHour(100, R2)), R1 + 61000);
    const kinds = bubbles(advance(engine, R2 + 5000)).map(b => b.kind);
    assert.equal(kinds.filter(kind => kind === 'quotaBack').length, 1, kinds.join(','));
});

test('a quota reset that happened while the screen was locked is announced on return', () => {
    const first = newEngine();
    first.statusInfo(status(A, fiveHour(80)), T0);
    first.statusInfo(status(A, fiveHour(96)), T0 + 1000);
    advance(first, T0 + 60000);
    const saved = JSON.parse(JSON.stringify(first.snapshot()));
    const second = newEngine();
    second.restore(saved, R1 + 900000);
    second.beginReplay();
    second.setEnvironment({quiet: false, discreet: false}, R1 + 900000);
    second.endReplay(R1 + 900000);
    assert.deepEqual(bubbles(advance(second, R1 + 960000)).map(b => b.kind), ['quotaBack']);
});

test('when the 7-day quota is the one blocking, the cat does not announce the 5-hour quota reset', () => {
    const engine = newEngine();
    engine.statusInfo(status(A, {fiveHour: {pct: 30, resetsAt: R1}, sevenDay: {pct: 100, resetsAt: WEEK}}), T0);
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit'}), T0 + 1000);
    const kinds = bubbles(advance(engine, R1 + 60000)).map(b => b.kind);
    assert.ok(!kinds.includes('quotaBack'), kinds.join(','));
});
