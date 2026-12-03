import {assert, test} from './harness.js';
import {A, REMINDERS, SETTINGS, T0, advance, bubbles, hook, newEngine, record, session} from './fixtures.js';

const PERMISSION = {tool: 'Bash', toolDetail: 'npm run build'};

function copy(engine) {
    return JSON.parse(JSON.stringify(engine.snapshot()));
}

test('a restored engine gets its sessions back', () => {
    const first = newEngine();
    first.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    const second = newEngine();
    second.restore(copy(first), T0 + 20000);
    assert.equal(session(second, A, T0 + 20000).state, 'permission');
    assert.equal(session(second, A, T0 + 20000).since, T0);
});

test('a restored engine does not repeat a bubble already shown', () => {
    const first = newEngine();
    first.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(first, T0 + 1000);
    const second = newEngine();
    second.restore(copy(first), T0 + 20000);
    assert.equal(bubbles(advance(second, T0 + 60000)).length, 0);
});

test('a restored engine keeps the planned reminders', () => {
    const first = newEngine(REMINDERS);
    first.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    first.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0 + 10}), T0 + 10);
    advance(first, T0 + 1000);
    const second = newEngine(REMINDERS);
    second.restore(copy(first), T0 + 20000);
    const shown = bubbles(advance(second, T0 + REMINDERS.remind.permission[0] + 1000));
    assert.deepEqual(shown.map(b => `${b.kind}.${b.stage}`), ['permission.1']);
});

test('a restored engine keeps the quota steps already announced', () => {
    const reset = T0 + 3 * 3600000;
    const info = pct => ({sessionId: A, sessionName: null, contextPct: null, fiveHour: {pct, resetsAt: reset}, sevenDay: null, cost: null});
    const first = newEngine();
    first.statusInfo(info(40), T0);
    first.statusInfo(info(51), T0 + 1000);
    advance(first, T0 + 20000);
    const second = newEngine();
    second.restore(copy(first), T0 + 30000);
    second.statusInfo(info(52), T0 + 31000);
    assert.equal(bubbles(advance(second, T0 + 60000)).length, 0);
});

test('an unreadable save is ignored without error', () => {
    const engine = newEngine();
    engine.restore({n: 'anything'}, T0);
    engine.restore(null, T0);
    engine.restore('text', T0);
    assert.equal(engine.view(T0).sessions.length, 0);
});

test('a save in another format is ignored', () => {
    const first = newEngine();
    first.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    const saved = copy(first);
    saved.version = 999;
    const second = newEngine();
    second.restore(saved, T0);
    assert.equal(second.view(T0).sessions.length, 0);
});

test('a save with damaged sessions keeps only the readable sessions', () => {
    const first = newEngine();
    first.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    const saved = copy(first);
    saved.sessions.push({id: 42, state: 'unknown'}, null, 'x');
    const second = newEngine();
    second.restore(saved, T0);
    assert.deepEqual(second.view(T0).sessions.map(s => s.id), [A]);
});

test('restoring then going quiet in a single call burns no reminder stage', () => {
    const first = newEngine();
    first.hookEvent(hook(A, 'Stop', {lastMessage: 'Shall we go on?'}), T0);
    first.setEnvironment({quiet: true}, T0);
    advance(first, T0 + 5000);
    let saved = copy(first);
    for (let cycle = 1; cycle <= 4; cycle++) {
        const next = newEngine();
        next.restore(saved, T0 + cycle * 60000);
        next.setEnvironment({quiet: true, discreet: false}, T0 + cycle * 60000);
        assert.equal(bubbles(advance(next, T0 + cycle * 60000 + 5000)).length, 0);
        saved = copy(next);
    }
    const last = newEngine();
    last.restore(saved, T0 + 300000);
    last.setEnvironment({quiet: false, discreet: false}, T0 + 300000);
    const shown = bubbles(advance(last, T0 + 310000));
    assert.deepEqual(shown.map(b => `${b.kind}.${b.stage}`), ['question.0']);
});
