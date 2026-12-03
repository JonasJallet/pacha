import {assert, test} from './harness.js';
import {A, B, C, T0, hook, newEngine, record, session} from './fixtures.js';

test('the panel lists first what waits for an answer, then what is working, then what is idle', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(B, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(C, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    assert.deepEqual(engine.view(T0).sessions.map(s => s.id), [C, B, A]);
});

test('among the waiting sessions, the oldest comes first', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0 + 5000);
    engine.hookEvent(hook(B, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    assert.deepEqual(engine.view(T0 + 6000).sessions.map(s => s.id), [B, A]);
});

test('when everything is idle, the cat is hidden and has no badge', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    const view = engine.view(T0);
    assert.equal(view.pose, 'hidden');
    assert.equal(view.badge, null);
    assert.equal(view.mood, 'calm');
});

test('a waiting session puts the cat on the lookout, with an urgent badge', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    const view = engine.view(T0);
    assert.equal(view.pose, 'peek');
    assert.deepEqual(view.badge, {count: 1, tone: 'urgent'});
    assert.equal(view.mood, 'waiting');
});

test('a done session not yet seen gives an info badge', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    assert.deepEqual(engine.view(T0).badge, {count: 1, tone: 'info'});
});

test('the badge counts what waits and what is done together, in the most urgent tone', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    engine.hookEvent(hook(B, 'StopFailure', {error: 'server_error'}), T0);
    assert.deepEqual(engine.view(T0).badge, {count: 2, tone: 'urgent'});
});

test('a seen session no longer counts in the badge', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.action({type: 'seen', sessionId: A}, T0 + 1000);
    const view = engine.view(T0 + 1000);
    assert.equal(view.badge, null);
    assert.equal(view.pose, 'hidden');
});

test('marking everything as seen empties the badge', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Done.'}), T0);
    engine.action({type: 'seenAll'}, T0 + 1000);
    assert.equal(engine.view(T0 + 1000).badge, null);
});

test('each panel line gives the state and since when', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    const line = session(engine, A, T0 + 3 * 60000);
    assert.equal(line.label, 'attend ta permission');
    assert.equal(line.sinceText, '3 min');
});

test('an untracked session says so in its label', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0}), T0);
    assert.equal(session(engine, A).label, 'travaille (non suivie)');
});

test('a suspended session says so in its label', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'stopped', startTime: '1000', ppid: 1}, T0);
    assert.match(session(engine, A).label, /^suspendue/);
});

test('a permission that became uncertain changes its label and leaves the badge', () => {
    const engine = newEngine({staleMs: 1000});
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.tick(T0 + 1001);
    const view = engine.view(T0 + 1001);
    assert.equal(view.sessions[0].label, 'attendait une permission ?');
    assert.equal(view.badge, null);
});

test('the context read from the status line appears on the session line', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo({sessionId: A, sessionName: null, contextPct: 43.2, fiveHour: null, sevenDay: null, cost: 1.5}, T0);
    assert.equal(session(engine, A).contextPct, 43);
});

test('the session name from the status line serves as the title', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.statusInfo({sessionId: A, sessionName: 'Invoice migration', contextPct: null, fiveHour: null, sevenDay: null, cost: null}, T0);
    assert.equal(session(engine, A).name, 'Invoice migration');
});

test('in discreet mode, the panel shows the folder and no detail', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(A, 'Stop', {title: 'Invoice migration', lastMessage: 'Everything is green.'}), T0);
    engine.setEnvironment({discreet: true}, T0);
    const line = session(engine, A);
    assert.equal(line.name, 'test');
    assert.equal(line.detail, '');
});

test('the mood rises with the number of reminders', () => {
    const engine = newEngine({remind: {permission: [1000, 2000], question: [], failed: []}});
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0}), T0);
    engine.tick(T0 + 700);
    assert.equal(engine.view(T0 + 700).mood, 'waiting');
    engine.action({type: 'bubbleClosed'}, T0 + 800);
    engine.tick(T0 + 2100);
    assert.equal(engine.view(T0 + 2100).mood, 'insisting');
});

test('the sick cat shows it, whatever else happens', () => {
    const engine = newEngine();
    engine.setEnvironment({sick: true}, T0);
    const view = engine.view(T0);
    assert.equal(view.mood, 'sick');
    assert.equal(view.pose, 'peek');
});
