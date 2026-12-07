import {assert, test} from './harness.js';
import {A, B, C, SETTINGS, T0, advance, hook, newEngine, record, session} from './fixtures.js';

test('a submitted prompt makes the session busy', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    assert.equal(session(engine, A).state, 'busy');
});

test('an end of turn makes the session done, with its last sentence', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'I fixed the test. Everything is green.'}), T0);
    assert.equal(session(engine, A).state, 'done');
    assert.equal(session(engine, A).detail, 'Everything is green.');
});

test('an end of turn that ends with a question becomes a question', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'It is ready.\n\nShall I run the tests?'}), T0);
    assert.equal(session(engine, A).state, 'question');
    assert.equal(session(engine, A).detail, 'Shall I run the tests?');
});

test('an end of turn with background tasks keeps their number', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'The build is running.', backgroundTasks: 2}), T0);
    assert.equal(session(engine, A).state, 'done');
    assert.equal(session(engine, A).background, 2);
});

test('an end of turn while agents still run in the background keeps the session busy', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Three searches are running.', backgroundAgents: 3, backgroundTasks: 1}), T0 + 60000);
    const line = session(engine, A, T0 + 60000);
    assert.equal(line.state, 'busy');
    assert.equal(line.since, T0);
    assert.equal(line.background, 3);
    assert.equal(line.label, 'travaille · 3 en fond');
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Two are left.', backgroundAgents: 2}), T0 + 90000);
    assert.equal(session(engine, A, T0 + 90000).label, 'travaille · 2 en fond');
    assert.equal(session(engine, A, T0 + 90000).since, T0);
});

test('the turn is done once the last background agent has reported', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'A search is running.', backgroundAgents: 1}), T0 + 60000);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Here is the study. It is complete.', backgroundTasks: 1}), T0 + 120000);
    const line = session(engine, A, T0 + 120000);
    assert.equal(line.state, 'done');
    assert.equal(line.since, T0 + 120000);
    assert.equal(line.background, 1);
    assert.equal(line.label, 'a fini');
});

test('a session first seen at an end of turn with agents running is busy', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'A search is running.', backgroundAgents: 2}), T0);
    assert.equal(session(engine, A).state, 'busy');
    assert.equal(session(engine, A).background, 2);
});

test('a question at the end of a turn is asked even while agents run', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'The searches are running.\n\nShall I also check the tests?', backgroundAgents: 2}), T0 + 60000);
    assert.equal(session(engine, A, T0 + 60000).state, 'question');
});

test('the registry going idle ends a turn kept busy by background agents', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0}), T0);
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'A search is running.', backgroundAgents: 1}), T0 + 60000);
    assert.equal(session(engine, A, T0 + 60000).state, 'busy');
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 90000}), T0 + 90000);
    assert.equal(session(engine, A, T0 + 90000).state, 'done');
});

test('a new prompt forgets the background tasks of the turn before', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.', backgroundTasks: 2}), T0);
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0 + 1000);
    assert.equal(session(engine, A, T0 + 1000).label, 'travaille');
});

test('a new prompt while agents still run goes back to plain working', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Two searches are running.', backgroundAgents: 2}), T0 + 60000);
    assert.equal(session(engine, A, T0 + 60000).label, 'travaille · 2 en fond');
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0 + 90000);
    const line = session(engine, A, T0 + 90000);
    assert.equal(line.state, 'busy');
    assert.equal(line.label, 'travaille');
    assert.equal(line.background, 0);
    assert.equal(line.since, T0);
});

test('a permission request puts the session on hold, with the tool and the command', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'npm run build'}), T0);
    assert.equal(session(engine, A).state, 'permission');
    assert.equal(session(engine, A).detail, 'Bash : npm run build');
});

test('a permission notification is enough without a prior request', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Notification', {notificationType: 'permission_prompt', message: 'Claude needs your permission to use Bash'}), T0);
    assert.equal(session(engine, A).state, 'permission');
    assert.equal(session(engine, A).detail, 'Claude needs your permission to use Bash');
});

test('the notification that follows a permission request does not replace its detail', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'npm run build'}), T0);
    engine.hookEvent(hook(A, 'Notification', {notificationType: 'permission_prompt', message: 'Claude needs your permission'}), T0 + 50);
    assert.equal(session(engine, A).detail, 'Bash : npm run build');
    assert.equal(session(engine, A).since, T0);
});

test('a dialog notification puts the session waiting for an answer', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Notification', {notificationType: 'elicitation_dialog', message: 'Which environment?'}), T0);
    assert.equal(session(engine, A).state, 'question');
});

test('an idle notification on a session thought busy marks it done', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'Notification', {notificationType: 'idle_prompt', message: 'Claude is waiting for your input'}), T0 + 60000);
    assert.equal(session(engine, A).state, 'done');
});

test('a stop on an error gives the failed state and its reason in plain words', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'StopFailure', {error: 'rate_limit', errorDetails: '429'}), T0);
    assert.equal(session(engine, A).state, 'failed');
    assert.equal(session(engine, A).detail, 'quota atteint');
});

test('an unknown stop reason stays readable', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'StopFailure', {error: 'new_code'}), T0);
    assert.equal(session(engine, A).detail, 'erreur inconnue');
});

test('the session end removes the session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'SessionEnd', {reason: 'prompt_input_exit'}), T0 + 1000);
    assert.equal(session(engine, A), undefined);
});

test('an unknown event does not change the state', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'FutureEvent'), T0 + 10);
    assert.equal(session(engine, A).state, 'busy');
});

test('a registry record creates an untracked session', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    assert.equal(session(engine, A).tracked, false);
    assert.equal(session(engine, A).state, 'idle');
    assert.equal(session(engine, A).name, 'test', 'the folder, without the registry number');
});

test('a session event makes the session tracked', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0 + 10);
    assert.equal(session(engine, A).tracked, true);
});

test('the registry going back to busy lifts a permission wait', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    assert.equal(session(engine, A).state, 'busy');
});

test('a registry record older than the current state is ignored', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 - 30000}), T0 + 100);
    assert.equal(session(engine, A).state, 'done');
});

test('the registry going idle without an end event gives a done session', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 - 1000}), T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 60000}), T0 + 60000);
    assert.equal(session(engine, A).state, 'done');
});

test('the end event that follows the registry completes the session without changing its date', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 - 1000}), T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 60000}), T0 + 60000);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Everything is green.'}), T0 + 60020);
    assert.equal(session(engine, A).detail, 'Everything is green.');
    assert.equal(session(engine, A).since, T0 + 60000);
});

test('the first idle record dates the session from its last status change', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 7200000}), T0);
    assert.equal(session(engine, A).state, 'idle');
    assert.equal(session(engine, A).since, T0 - 7200000);
});

test('the registry waiting on a dialog puts the session waiting for an answer', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0}), T0);
    assert.equal(session(engine, A).state, 'question');
});

test('the registry waiting on a permission puts the session waiting for permission', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'permission prompt', statusUpdatedAt: T0}), T0);
    assert.equal(session(engine, A).state, 'permission');
});

test('the waiting registry does not downgrade a known permission to a plain question', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0 + 20}), T0 + 20);
    assert.equal(session(engine, A).state, 'permission');
    assert.equal(session(engine, A).detail, 'Bash : ls');
});

test('an unknown registry status does not change the state', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0}), T0);
    engine.registryRecord(record(A, 111, {status: 'future-status', statusUpdatedAt: T0 + 1000}), T0 + 1000);
    assert.equal(session(engine, A).state, 'busy');
});

test('a new session id for the same process replaces the old session', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.registryRecord(record(B, 111), T0 + 1000);
    assert.equal(session(engine, A), undefined);
    assert.ok(session(engine, B));
});

test('the registry record going away removes the session', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.registryGone(111, T0 + 1000);
    assert.equal(session(engine, A), undefined);
});

test('the name given by the user wins over the title, which wins over the folder', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    assert.equal(session(engine, A).name, 'test');
    engine.hookEvent(hook(A, 'UserPromptSubmit', {title: 'Invoice migration'}), T0 + 10);
    assert.equal(session(engine, A).name, 'Invoice migration');
    engine.registryRecord(record(A, 111, {name: 'invoices', nameSource: 'user', status: 'busy', statusUpdatedAt: T0 + 20}), T0 + 20);
    assert.equal(session(engine, A).name, 'invoices');
});

test('without registry or title, the session is named after its folder', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    assert.equal(session(engine, A).name, 'test');
});

test('a title that is too long is cut', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit', {title: 'A title that is really much too long to fit in a cat bubble'}), T0);
    assert.ok(session(engine, A).name.length <= 32, session(engine, A).name);
});

test('a suspended session is marked, then unmarked when it resumes', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'stopped', startTime: '1000', ppid: 1}, T0 + 10);
    assert.equal(session(engine, A).suspended, true);
    engine.processInfo(111, {state: 'running', startTime: '1000', ppid: 1}, T0 + 20);
    assert.equal(session(engine, A).suspended, false);
});

test('a vanished process removes the session', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'missing'}, T0 + 10);
    assert.equal(session(engine, A), undefined);
});

test('a process id reused by another program is treated as gone', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.processInfo(111, {state: 'running', startTime: '9999', ppid: 1}, T0 + 10);
    assert.equal(session(engine, A), undefined);
});

test('a new registry record asks for a process check', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    assert.ok(engine.drainEffects().some(e => e.type === 'checkProcess' && e.pid === 111));
});

test('an end of turn asks for the status line of the session to be read', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    assert.ok(engine.drainEffects().some(e => e.type === 'readStatus' && e.sessionId === A));
});

test('a done session goes back to idle after the set delay', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    advance(engine, T0 + SETTINGS.doneRestMs + 1);
    assert.equal(session(engine, A, T0 + SETTINGS.doneRestMs + 1).state, 'idle');
});

test('marking a done session as seen makes it idle', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    engine.action({type: 'seen', sessionId: A}, T0 + 1000);
    assert.equal(session(engine, A).state, 'idle');
});

test('marking a permission as seen keeps it waiting, but seen', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.action({type: 'seen', sessionId: A}, T0 + 1000);
    assert.equal(session(engine, A).state, 'permission');
    assert.equal(session(engine, A).seen, true);
});

test('a permission that nothing confirms becomes uncertain after the delay', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    advance(engine, T0 + SETTINGS.staleMs + 1);
    assert.equal(session(engine, A, T0 + SETTINGS.staleMs + 1).uncertain, true);
});

test('a permission confirmed by the registry does not become uncertain', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0 + 30}), T0 + 30);
    advance(engine, T0 + SETTINGS.staleMs + 1);
    assert.equal(session(engine, A, T0 + SETTINGS.staleMs + 1).uncertain, false);
});

test('three sessions stay separate', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Done.'}), T0);
    engine.hookEvent(hook(C, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    assert.deepEqual(['busy', 'done', 'permission'], [A, B, C].map(id => session(engine, id).state));
});

test('after a registry scan, sessions whose record is gone are removed', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.registryRecord(record(B, 222), T0);
    engine.hookEvent(hook(C, 'UserPromptSubmit'), T0);
    engine.registrySync([222], T0 + 1000);
    assert.deepEqual(engine.view(T0 + 1000).sessions.map(s => s.id).sort(), [B, C]);
});

test('a refresh request checks each process and rereads each status line', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(B, 'UserPromptSubmit'), T0);
    engine.drainEffects();
    engine.requestRefresh(T0 + 1000);
    const effects = engine.drainEffects();
    assert.deepEqual(effects.filter(e => e.type === 'checkProcess').map(e => e.pid), [111]);
    assert.deepEqual(effects.filter(e => e.type === 'readStatus').map(e => e.sessionId).sort(), [A, B]);
});

test('the idle registry does not downgrade an end of turn that asks a question', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Shall we go on?'}), T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 300}), T0 + 300);
    assert.equal(session(engine, A).state, 'question');
    assert.equal(session(engine, A).detail, 'Shall we go on?');
});

test('for an untracked session, the idle registry ends a wait', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0}), T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    assert.equal(session(engine, A).state, 'done');
});

test('a truncated end of turn keeps the known number of background tasks', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'The build is running.', backgroundTasks: 2}), T0);
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0 + 1000);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Again.', backgroundTasks: 3}), T0 + 2000);
    engine.hookEvent(hook(A, 'Stop', {partial: true}), T0 + 2100);
    assert.equal(session(engine, A).background, 3);
});

test('the registry scan has the process of each kept session checked again', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 111), T0);
    engine.drainEffects();
    engine.registrySync([111], T0 + 1000);
    assert.ok(engine.drainEffects().some(e => e.type === 'checkProcess' && e.pid === 111));
});

test('the registry scan removes a session with no known process and silent for a long time', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    engine.hookEvent(hook(B, 'UserPromptSubmit'), T0 + SETTINGS.doneRestMs);
    engine.registrySync([], T0 + SETTINGS.doneRestMs + 60000);
    assert.deepEqual(engine.view(T0 + SETTINGS.doneRestMs + 60000).sessions.map(s => s.id), [B]);
});

test('a refused permission (idle registry, no end of turn) is no longer waiting', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0 + 10}), T0 + 10);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 20000}), T0 + 20000);
    assert.equal(session(engine, A).state, 'done');
    assert.equal(engine.view(T0 + 20000).badge?.tone, 'info');
});

test('a question confirmed by the registry, then cancelled, is no longer waiting', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'input needed', statusUpdatedAt: T0 + 1000}), T0 + 1000);
    assert.equal(session(engine, A).state, 'question');
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 20000}), T0 + 20000);
    assert.equal(session(engine, A).state, 'done');
});

test('a permission that became uncertain is certain again when the registry confirms it', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'ls'}), T0);
    engine.tick(T0 + SETTINGS.staleMs + 1000);
    assert.equal(session(engine, A, T0 + SETTINGS.staleMs + 1000).uncertain, true);
    engine.registryRecord(record(A, 111, {status: 'waiting', waitingFor: 'dialog open', statusUpdatedAt: T0 + 50}), T0 + SETTINGS.staleMs + 2000);
    const view = engine.view(T0 + SETTINGS.staleMs + 2000);
    assert.equal(view.sessions[0].uncertain, false);
    assert.deepEqual(view.badge, {count: 1, tone: 'urgent'});
});
