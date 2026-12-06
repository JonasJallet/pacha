import {assert, test} from './harness.js';
import {A, B, T0} from './fixtures.js';
import {PATHS, memoryPlatform, settle} from './memory-platform.js';
import {Conductor} from '../../core/conductor.js';

function hook(sessionId, event, fields = {}) {
    return JSON.stringify({session_id: sessionId, cwd: '/home/x/Dev/shop', hook_event_name: event, ...fields});
}

function record(sessionId, pid, fields = {}) {
    return JSON.stringify({
        pid, sessionId, cwd: '/home/x/Dev/shop', name: `shop-${pid}`, nameSource: 'derived',
        status: 'idle', waitingFor: null, statusUpdatedAt: T0 - 1000, procStart: '1000', kind: 'interactive',
        ...fields,
    });
}

async function boot(prepare = () => {}, {firstRun = false} = {}) {
    const platform = memoryPlatform();
    if (!firstRun)
        platform.mkdir(PATHS.runtime);
    prepare(platform);
    const conductor = new Conductor(platform);
    conductor.start();
    await settle();
    return {platform, conductor, view: platform.views[0] ?? null};
}

const kinds = view => view.bubbles.map(bubble => bubble.kind);
const sessionOf = (conductor, platform, id) => conductor.engine.view(platform.time).sessions.find(line => line.id === id);

test('conductor: on the first start, it creates its folders and the view, and says hello', async () => {
    const {platform, conductor, view} = await boot(() => {}, {firstRun: true});
    for (const folder of [PATHS.events, PATHS.status, PATHS.config, PATHS.state])
        assert.ok(platform.has(folder), `folder ${folder}`);
    assert.ok(view, 'view built');
    assert.equal(view.options.settings.size, 128);
    assert.equal(view.options.safe, false);
    assert.equal(view.options.home, null);
    assert.equal(typeof view.options.onAction, 'function');
    assert.deepEqual(platform.watched().sort(), [PATHS.config, PATHS.events, PATHS.registry].sort());
    assert.deepEqual(kinds(view), [], 'no bubble before the settle delay');
    await platform.advance(1000);
    assert.deepEqual(kinds(view), ['hello']);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: no hello when the cat has already run', async () => {
    const {platform, conductor, view} = await boot();
    await platform.advance(5000);
    assert.deepEqual(kinds(view), []);
    assert.equal(view.last().pose, 'hidden');
    conductor.stop();
});

test('conductor: without a registry folder, it does not watch it and says so', async () => {
    const platform = memoryPlatform({registry: false});
    platform.mkdir(PATHS.runtime);
    const conductor = new Conductor(platform);
    conductor.start();
    await settle();
    assert.deepEqual(platform.watched().sort(), [PATHS.config, PATHS.events].sort());
    assert.equal(conductor.health.registryFound, false);
    assert.match(platform.views[0].options.describeHealth(), /registre des sessions introuvable/);
    conductor.stop();
});

test('conductor: unreadable data prevents the start, without an exception', async () => {
    const {platform, conductor, view} = await boot(p => p.put(`${PATHS.data}/languages/fr.json`, '{broken'));
    assert.equal(view, null);
    assert.equal(conductor.alive, false);
    assert.equal(platform.failures.length, 1);
    assert.match(platform.failures[0], /cannot start/);
    assert.equal(platform.stops, 1);
});

test('conductor: the user settings and preferences are read at start', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(PATHS.userSettings, {size: 144});
        p.put(PATHS.prefs, {discreet: true, quiet: true, home: 0.25});
    });
    assert.equal(view.options.settings.size, 144);
    assert.deepEqual(view.options.home, {screen: null, fraction: 0.25}, 'the old number: a fraction on the primary screen');
    const state = conductor.engine.view(platform.time);
    assert.equal(state.discreet, true);
    assert.equal(state.quiet, true);
    conductor.stop();
});

test('conductor: the session title comes from the end of its transcript', async () => {
    const journal = `/home/.claude/projects/-home-x-Dev-private/${A}.jsonl`;
    const {conductor, view} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {cwd: '/home/x/Dev/private', name: 'private-79'}));
        p.put(journal, `{"type":"user"}\n{"type":"ai-title","aiTitle":"Invoice redesign","sessionId":"${A}"}\n`);
    });
    const line = view.last().sessions.find(session => session.id === A);
    assert.equal(line?.name, 'Invoice redesign', JSON.stringify(line));
    conductor.stop();
});

test('conductor: without a transcript, the session keeps its folder name', async () => {
    const {conductor, view} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {cwd: '/home/x/Dev/private', name: 'private-79'}));
    });
    assert.equal(view.last().sessions.find(session => session.id === A)?.name, 'private');
    assert.equal(conductor.errors, 0);
    conductor.stop();
});

test('conductor: after a stop, no summary, the waiting session gets its bubble', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.events}/1.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}), T0 - 60000);
        p.put(`${PATHS.events}/2.json`, hook(A, 'Stop', {last_assistant_message: 'Done.'}), T0 - 30000);
        p.put(`${PATHS.events}/3.json`, hook(B, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}), T0 - 20000);
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {statusUpdatedAt: T0 - 30000}));
        p.put(`${PATHS.registry}/102.json`, record(B, 102, {status: 'waiting', waitingFor: 'permission prompt', statusUpdatedAt: T0 - 20000}));
    });
    assert.deepEqual(kinds(view), [], 'nothing comes out during the replay');
    assert.equal(conductor.health.events, 3);
    assert.deepEqual([1, 2, 3].map(n => platform.has(`${PATHS.events}/${n}.json`)), [false, false, false], 'events read then removed');
    assert.equal(sessionOf(conductor, platform, A).state, 'done');
    assert.equal(sessionOf(conductor, platform, B).state, 'permission');
    await platform.advance(1000);
    assert.deepEqual(kinds(view), ['permission']);
    assert.equal(view.last().badge.count, 2);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: the fresher registry corrects what old events say', async () => {
    const {platform, conductor} = await boot(p => {
        p.put(`${PATHS.events}/1.json`, hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}), T0 - 600000);
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'idle', statusUpdatedAt: T0 - 5000}));
    });
    assert.equal(sessionOf(conductor, platform, A).state, 'done', 'the permission from ten minutes ago is no longer pending');
    conductor.stop();
});

test('conductor: pending events are played from oldest to newest', async () => {
    const {platform, conductor} = await boot(p => {
        p.put(`${PATHS.events}/9.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}), T0 - 50000);
        p.put(`${PATHS.events}/1.json`, hook(A, 'Stop', {last_assistant_message: 'Finished.'}), T0 - 10000);
    });
    assert.equal(sessionOf(conductor, platform, A).state, 'done');
    conductor.stop();
});

test('conductor: a registry session whose process is gone is forgotten', async () => {
    const {platform, conductor} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'}));
        p.processes.set(101, {state: 'missing'});
    });
    assert.equal(sessionOf(conductor, platform, A), undefined);
    conductor.stop();
});

test('conductor: an unknown start time does not make the session forgotten', async () => {
    const {platform, conductor} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'}));
        p.processes.set(101, {state: 'running', startTime: null, ppid: null});
    });
    assert.equal(sessionOf(conductor, platform, A).state, 'busy');
    conductor.stop();
});

test('conductor: the state carries over from one start to the next', async () => {
    const {platform, conductor} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(sessionOf(conductor, platform, A).state, 'busy');
    conductor.stop();
    await settle();
    assert.ok(platform.json(PATHS.snapshot), 'state saved on stop');
    const next = new Conductor(platform);
    next.start();
    await settle();
    assert.equal(sessionOf(next, platform, A).state, 'busy');
    next.stop();
});

test('conductor: an event dropped while running makes the cat speak', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    platform.drop(PATHS.events, '2.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'npm test'}}));
    await platform.advance(1000);
    assert.deepEqual(kinds(view), ['permission']);
    assert.equal(view.last().badge.tone, 'urgent');
    assert.equal(platform.has(`${PATHS.events}/1.json`), false);
    assert.equal(conductor.health.events, 2);
    conductor.stop();
});

test('conductor: only a file written and closed is read', async () => {
    const {platform, conductor} = await boot();
    platform.put(`${PATHS.events}/1.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    platform.emit(PATHS.events, '1.json', 'changed');
    await platform.advance(500);
    assert.equal(conductor.health.events, 0);
    platform.emit(PATHS.events, '1.json', 'written');
    await platform.advance(500);
    assert.equal(conductor.health.events, 1);
    conductor.stop();
});

test('conductor: a fresh truncated event is read again once, a little later', async () => {
    const {platform, conductor} = await boot();
    const whole = hook(A, 'Stop', {last_assistant_message: 'Everything is in place. Shall I go ahead?'});
    platform.drop(PATHS.events, '1.json', whole.slice(0, 60));
    await settle();
    assert.equal(conductor.health.events, 0, 'not counted yet: a second read is planned');
    assert.ok(platform.has(`${PATHS.events}/1.json`), 'the file stays in place until the second read');
    platform.put(`${PATHS.events}/1.json`, whole);
    await platform.advance(200);
    assert.equal(conductor.health.events, 1);
    assert.equal(conductor.health.unreadable, 0);
    assert.equal(sessionOf(conductor, platform, A).state, 'question', 'the end of the message, written afterwards, is read');
    assert.equal(platform.has(`${PATHS.events}/1.json`), false);
    conductor.stop();
});

test('conductor: still truncated, the event is used for what it contains', async () => {
    const {platform, conductor} = await boot();
    const whole = hook(A, 'Stop', {last_assistant_message: 'Everything is in place. Shall I go ahead?'});
    platform.drop(PATHS.events, '1.json', whole.slice(0, whole.length - 12));
    await platform.advance(200);
    assert.equal(conductor.health.events, 1);
    assert.equal(conductor.health.unreadable, 0);
    assert.ok(sessionOf(conductor, platform, A), 'the session is known despite the cut');
    conductor.stop();
});

test('conductor: an event pending at start is never read twice', async () => {
    const whole = hook(A, 'Stop', {last_assistant_message: 'Finished.'});
    const {platform, conductor} = await boot(p => p.put(`${PATHS.events}/1.json`, whole.slice(0, whole.length - 5), T0 - 5000));
    assert.equal(conductor.health.events, 1, 'read at once during the disk replay');
    assert.equal(platform.alarms().some(alarm => alarm.at - platform.time === 150), false);
    conductor.stop();
});

test('conductor: an unreadable file is counted and removed', async () => {
    const {platform, conductor} = await boot();
    platform.drop(PATHS.events, '1.json', 'not json');
    await platform.advance(300);
    assert.equal(conductor.health.unreadable, 1);
    assert.equal(platform.has(`${PATHS.events}/1.json`), false);
    assert.equal(conductor.errors, 0);
    conductor.stop();
});

test('conductor: registry signals are batched before reading', async () => {
    const {platform, conductor} = await boot();
    platform.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy', statusUpdatedAt: T0}));
    for (const type of ['changed', 'changed', 'written'])
        platform.emit(PATHS.registry, '101.json', type);
    platform.emit(PATHS.registry, 'other.txt', 'written');
    await platform.advance(100);
    assert.equal(conductor.health.registry, 0, 'nothing before 120 ms');
    await platform.advance(50);
    assert.equal(conductor.health.registry, 1, 'a single read for three signals');
    assert.equal(sessionOf(conductor, platform, A).state, 'busy');
    conductor.stop();
});

test('conductor: a removed registry record removes the session', async () => {
    const {platform, conductor} = await boot(p => p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'})));
    assert.ok(sessionOf(conductor, platform, A));
    platform.files.remove(`${PATHS.registry}/101.json`);
    platform.emit(PATHS.registry, '101.json', 'deleted');
    await platform.advance(200);
    assert.equal(sessionOf(conductor, platform, A), undefined);
    conductor.stop();
});

test('conductor: the status line copy is read a little after the event', async () => {
    const {platform, conductor} = await boot();
    platform.put(`${PATHS.status}/${A}.json`, {session_id: A, session_name: 'Migration', context_window: {used_percentage: 60}});
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(1000);
    assert.equal(sessionOf(conductor, platform, A).contextPct, null, 'not before 1.2 s');
    await platform.advance(400);
    assert.equal(sessionOf(conductor, platform, A).contextPct, 60);
    assert.equal(sessionOf(conductor, platform, A).name, 'Migration');
    conductor.stop();
});

test('conductor: the end of a session removes its status line copy', async () => {
    const {platform, conductor} = await boot();
    platform.put(`${PATHS.status}/${A}.json`, {session_id: A});
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    platform.drop(PATHS.events, '2.json', hook(A, 'SessionEnd', {reason: 'exit'}));
    await platform.advance(100);
    assert.equal(platform.has(`${PATHS.status}/${A}.json`), false);
    conductor.stop();
});

test('conductor: the stop file prevents any start', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.stop, ''));
    assert.equal(view, null, 'no view');
    assert.equal(conductor.alive, false);
    assert.equal(platform.has(PATHS.events), false, 'nothing is created');
    assert.deepEqual(platform.watched(), []);
    assert.equal(platform.stops, 1);
    assert.match(platform.logs.join('\n'), /stopped: the file/);
});

test('conductor: the stop file dropped while running stops the cat', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.config, 'stop', '');
    await platform.advance(300);
    assert.equal(conductor.alive, true, 'not before the batching delay');
    await platform.advance(200);
    assert.equal(conductor.alive, false);
    assert.equal(view.destroyed, true);
    assert.deepEqual(platform.watched(), []);
    assert.equal(platform.alarms().length, 0, 'no timer left');
    assert.equal(platform.stops, 1);
    assert.ok(platform.json(PATHS.health), 'last state written');
    assert.equal(platform.has(PATHS.marker), false, 'clean stop: marker removed');
});

test('conductor: the start marker is set, then removed after ten seconds', async () => {
    const {platform, conductor} = await boot();
    assert.ok(platform.has(PATHS.marker));
    await platform.advance(9000);
    assert.ok(platform.has(PATHS.marker));
    await platform.advance(1500);
    assert.equal(platform.has(PATHS.marker), false);
    conductor.stop();
});

test('conductor: after an interrupted start, the next one is in safe mode', async () => {
    const first = await boot(() => {}, {firstRun: true});
    const conductor = new Conductor(first.platform);
    first.platform.views.length = 0;
    conductor.start();
    await settle();
    const [view] = first.platform.views;
    assert.equal(conductor.safe, true);
    assert.equal(view.options.safe, true);
    assert.match(first.platform.warnings.join('\n'), /safe mode/);
    assert.match(view.options.describeHealth(), /mode sans échec/);
    conductor.stop();
    await settle();
    const next = new Conductor(first.platform);
    next.start();
    await settle();
    assert.equal(next.safe, false, 'after a clean stop, the next start is normal');
    next.stop();
    first.conductor.stop();
});

test('conductor: in safe mode, no hello even on the first start', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.marker, '1'), {firstRun: true});
    assert.equal(conductor.safe, true);
    await platform.advance(2000);
    assert.deepEqual(kinds(view), []);
    conductor.stop();
});

test('conductor: five errors make the cat sick, twenty-five stop it', async () => {
    const {platform, conductor, view} = await boot();
    platform.failing.push((operation, path) => operation === 'remove' && path.startsWith(PATHS.events));
    for (let n = 1; n <= 4; n++)
        platform.drop(PATHS.events, `${n}.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 4);
    assert.equal(conductor.engine.view(platform.time).sick, false);
    platform.drop(PATHS.events, '5.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 5);
    assert.equal(conductor.engine.view(platform.time).sick, true);
    assert.equal(view.last().mood, 'sick');
    assert.deepEqual(kinds(view), ['sick'], 'the cat says it cannot see well anymore');
    for (let n = 6; n <= 24; n++)
        platform.drop(PATHS.events, `${n}.json`, hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 24);
    assert.equal(conductor.alive, true);
    platform.drop(PATHS.events, '25.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 25);
    assert.equal(conductor.alive, false);
    assert.equal(view.destroyed, true);
    assert.match(platform.warnings.join('\n'), /too many errors/);
    assert.equal(platform.stops, 1);
});

test('conductor: an error in the view is counted, not propagated', async () => {
    const {platform, conductor, view} = await boot();
    view.showBubble = () => {
        throw new Error('broken view');
    };
    platform.drop(PATHS.events, '1.json', JSON.stringify({pacha: 'test'}));
    await platform.advance(100);
    assert.equal(conductor.errors, 1);
    assert.equal(conductor.lastError, 'broken view');
    assert.equal(conductor.alive, true);
    conductor.stop();
});

test('conductor: a read cancelled by the stop is not an error', async () => {
    const platform = memoryPlatform();
    platform.mkdir(PATHS.runtime);
    const conductor = new Conductor(platform);
    conductor.start();
    conductor.stop();
    await settle();
    assert.equal(conductor.errors, 0);
    assert.equal(platform.failures.length, 0);
    assert.equal(platform.views.length, 0);
    assert.equal(platform.stops, 1);
});

test('conductor: an engine that keeps asking to run again is slowed down', async () => {
    const {platform, conductor} = await boot();
    const engine = conductor.engine;
    const tick = engine.tick.bind(engine);
    let ticks = 0;
    engine.tick = at => {
        ticks++;
        return tick(at);
    };
    engine.nextDeadline = () => platform.time + 1;
    conductor.pump();
    await platform.advance(200);
    assert.equal(conductor.errors, 1);
    assert.match(conductor.lastError, /deadlines too close together/);
    assert.equal(ticks, 20, 'twenty close wakeups are tolerated');
    await platform.advance(4000);
    assert.equal(ticks, 20, 'then the engine is not woken again before five seconds');
    await platform.advance(1200);
    assert.equal(ticks, 21);
    conductor.stop();
});

test('conductor: a watched folder that disappears is no longer watched', async () => {
    const {platform, conductor} = await boot();
    assert.ok(platform.watched().includes(PATHS.registry));
    assert.equal(conductor.watches.length, 3);
    platform.rmdir(PATHS.registry);
    platform.emit(PATHS.registry, 'sessions', 'gone');
    await settle();
    assert.equal(platform.watched().includes(PATHS.registry), false);
    assert.equal(conductor.watches.length, 2);
    assert.equal(conductor.errors, 0);
    conductor.stop();
});

test('conductor: settings are reloaded live', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.config, 'settings.json', JSON.stringify({settleMs: 150}));
    platform.emit(PATHS.config, 'unrelated.txt', 'written');
    await platform.advance(500);
    assert.equal(conductor.settings.settleMs, 150);
    assert.equal(view.calls.filter(call => call[0] === 'applySettings').length, 1);
    conductor.stop();
});

test('conductor: quiet and discreet modes are kept in the preferences', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(1000);
    view.options.onAction({type: 'quiet', value: true});
    view.options.onAction({type: 'discreet', value: true});
    await settle();
    assert.deepEqual(platform.json(PATHS.prefs), {quiet: true, discreet: true});
    assert.equal(view.last().quiet, true);
    assert.equal(view.last().discreet, true);
    view.options.onAction({type: 'quiet', value: false});
    await settle();
    assert.equal(view.last().quiet, false);
    assert.equal(platform.json(PATHS.prefs).quiet, false);
    conductor.stop();
});

test('conductor: coat, pattern, sound and volume are kept and sent back to the view', async () => {
    const {platform, conductor, view} = await boot();
    assert.deepEqual(view.options.prefs, {coat: null, pattern: null, sound: true, volume: 50, closeMs: 10000, language: 'fr', hooked: null, outdated: false, discreet: false, languageShown: 'fr', languageSystem: 'fr'});
    view.options.onAction({type: 'coat', value: 'ginger'});
    view.options.onAction({type: 'pattern', value: 'tabby'});
    view.options.onAction({type: 'sound', value: false});
    view.options.onAction({type: 'volume', value: 30});
    await settle();
    const prefs = platform.json(PATHS.prefs);
    assert.deepEqual({coat: prefs.coat, pattern: prefs.pattern, sound: prefs.sound, volume: prefs.volume},
        {coat: 'ginger', pattern: 'tabby', sound: false, volume: 30});
    const sent = view.calls.filter(call => call[0] === 'applyPrefs');
    assert.equal(sent.length, 4, 'one update per choice');
    assert.deepEqual(sent[sent.length - 1][1], {coat: 'ginger', pattern: 'tabby', sound: false, volume: 30, closeMs: 10000, language: 'fr', hooked: null, outdated: false, discreet: false, languageShown: 'fr', languageSystem: 'fr'});
    conductor.stop();
});

test('conductor: the close delay is kept and followed', async () => {
    const {platform, conductor, view} = await boot();
    assert.equal(view.options.prefs.closeMs, 10000, '10 s at start');
    view.options.onAction({type: 'closeMs', value: 5000});
    await settle();
    assert.equal(platform.json(PATHS.prefs).closeMs, 5000);
    const sent = view.calls.filter(call => call[0] === 'applyPrefs');
    assert.equal(sent[sent.length - 1][1].closeMs, 5000);
    platform.drop(PATHS.events, '1.json', hook(A, 'Stop', {last_assistant_message: 'Finished.'}));
    await platform.advance(2000);
    const shown = view.bubbles[view.bubbles.length - 1];
    assert.ok(shown && shown.hideAt - platform.time <= 5000 && shown.hideAt - platform.time > 3000, JSON.stringify(shown));
    conductor.stop();
});

test('conductor: "Never" is kept', async () => {
    const first = await boot();
    first.view.options.onAction({type: 'closeMs', value: null});
    await settle();
    assert.equal(first.platform.json(PATHS.prefs).closeMs, null);
    first.conductor.stop();
    const again = await boot(p => p.put(PATHS.prefs, {closeMs: null}));
    assert.equal(again.view.options.prefs.closeMs, null);
    again.conductor.stop();
});

test('conductor: a damaged delay means 10 s', async () => {
    for (const bad of [7, '5 s', 12345, -1]) {
        const {conductor, view} = await boot(p => p.put(PATHS.prefs, {closeMs: bad}));
        assert.equal(view.options.prefs.closeMs, 10000, JSON.stringify(bad));
        conductor.stop();
    }
});

test('conductor: an invalid choice is ignored', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.prefs, {coat: 'black'}));
    for (const action of [{type: 'volume', value: 150}, {type: 'volume', value: 12.5}, {type: 'sound', value: 'yes'},
        {type: 'coat', value: 42}, {type: 'pattern', value: '../x'}, {type: 'coat', value: 'A'},
        {type: 'closeMs', value: 12345}, {type: 'closeMs', value: '10 s'}])
        view.options.onAction(action);
    await settle();
    assert.equal(view.calls.filter(call => call[0] === 'applyPrefs').length, 0);
    assert.deepEqual(platform.json(PATHS.prefs), {coat: 'black'});
    conductor.stop();
});

test('conductor: damaged preferences give the defaults', async () => {
    const {conductor, view} = await boot(p => p.put(PATHS.prefs, {coat: 42, pattern: '../x', volume: 'loud', sound: null}));
    assert.deepEqual(view.options.prefs, {coat: null, pattern: null, sound: true, volume: 50, closeMs: 10000, language: 'fr', hooked: null, outdated: false, discreet: false, languageShown: 'fr', languageSystem: 'fr'});
    conductor.stop();
});

test('conductor: a view without applyPrefs (the GNOME extension) breaks nothing', async () => {
    const {platform, conductor, view} = await boot();
    delete view.applyPrefs;
    view.options.onAction({type: 'volume', value: 20});
    await settle();
    assert.equal(platform.json(PATHS.prefs).volume, 20);
    assert.equal(conductor.errors, 0);
    conductor.stop();
});

test('conductor: the cat position is kept, then forgotten on request', async () => {
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'home', fraction: 0.4});
    await settle();
    assert.deepEqual(platform.json(PATHS.prefs).home, {screen: null, fraction: 0.4});
    view.options.onAction({type: 'resetHome'});
    await settle();
    assert.equal(platform.json(PATHS.prefs).home, null);
    assert.ok(view.calls.includes('resetHome'));
    conductor.stop();
});

test('conductor: the position remembers its screen', async () => {
    const first = await boot();
    first.view.options.onAction({type: 'home', screen: 'DP-1', fraction: 0.4});
    await settle();
    assert.deepEqual(first.platform.json(PATHS.prefs).home, {screen: 'DP-1', fraction: 0.4});
    first.conductor.stop();
    const second = await boot(p => p.put(PATHS.prefs, {home: {screen: 'DP-1', fraction: 0.4}}));
    assert.deepEqual(second.view.options.home, {screen: 'DP-1', fraction: 0.4});
    second.conductor.stop();
});

test('conductor: a damaged position means null, and is not saved', async () => {
    for (const broken of [{screen: 3, fraction: 0.5}, {screen: 'DP-1', fraction: 2}, {screen: 'x'.repeat(65), fraction: 0.5}, 'x', -0.5]) {
        const {conductor, view} = await boot(p => p.put(PATHS.prefs, {home: broken}));
        assert.equal(view.options.home, null, JSON.stringify(broken));
        conductor.stop();
    }
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'home', screen: 7, fraction: 0.5});
    view.options.onAction({type: 'home', screen: 'DP-1', fraction: 'far'});
    await settle();
    assert.equal(platform.json(PATHS.prefs)?.home ?? null, null);
    conductor.stop();
});

test('conductor: the "home" command sends the cat back to its spot', async () => {
    const {platform, conductor, view} = await boot(p => p.put(PATHS.prefs, {home: 0.3}));
    assert.deepEqual(view.options.home, {screen: null, fraction: 0.3});
    platform.drop(PATHS.events, 'command-1.json', JSON.stringify({pacha: 'home'}));
    await settle();
    assert.ok(view.calls.includes('resetHome'), JSON.stringify(view.calls));
    assert.equal(platform.json(PATHS.prefs).home, null);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: play and pet gestures are passed on', async () => {
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'play'});
    assert.ok(view.calls.includes('startPlay'));
    view.options.onAction({type: 'playEnd', n: 3});
    view.options.onAction({type: 'pet'});
    await platform.advance(100);
    assert.deepEqual(kinds(view), [], 'neither a score nor a kind word');
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: the yarn action and the yarn command ask the view to start the yarn game', async () => {
    const {platform, conductor, view} = await boot();
    view.options.onAction({type: 'yarn'});
    assert.equal(view.calls.filter(call => call === 'startYarn').length, 1, 'from the board');
    platform.drop(PATHS.events, 'command-1.json', JSON.stringify({pacha: 'yarn'}));
    await platform.advance(100);
    assert.equal(view.calls.filter(call => call === 'startYarn').length, 2, 'from the command line');
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: neither starts the yarn game while a bubble is shown', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.events, 'command-1.json', JSON.stringify({pacha: 'test'}));
    await platform.advance(100);
    assert.deepEqual(kinds(view), ['test']);
    view.options.onAction({type: 'yarn'});
    platform.drop(PATHS.events, 'command-2.json', JSON.stringify({pacha: 'yarn'}));
    await platform.advance(100);
    assert.ok(!view.calls.includes('startYarn'), JSON.stringify(view.calls));
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: the health report says whether a bubble is shown', async () => {
    const {platform, conductor} = await boot();
    platform.drop(PATHS.events, 'command-1.json', JSON.stringify({pacha: 'dump'}));
    await platform.advance(100);
    assert.equal(platform.json(PATHS.health).bubble, false);
    platform.drop(PATHS.events, 'command-2.json', JSON.stringify({pacha: 'test'}));
    await platform.advance(100);
    platform.drop(PATHS.events, 'command-3.json', JSON.stringify({pacha: 'dump'}));
    await platform.advance(100);
    assert.equal(platform.json(PATHS.health).bubble, true);
    conductor.stop();
});

test('conductor: commands dropped by the command line are run', async () => {
    const {platform, conductor, view} = await boot();
    const send = (name, command, argument) =>
        platform.drop(PATHS.events, `command-${name}.json`, JSON.stringify({pacha: command, argument}));
    send(1, 'test');
    await platform.advance(100);
    assert.deepEqual(kinds(view), ['test']);
    send(2, 'pet');
    send(3, 'play');
    send(4, 'quiet', 'on');
    send(5, 'discreet', 'on');
    send(6, 'dump');
    await platform.advance(100);
    assert.ok(view.calls.includes('pet') && view.calls.includes('startPlay'));
    assert.equal(view.last().quiet, true);
    assert.equal(view.last().discreet, true);
    const health = platform.json(PATHS.health);
    assert.equal(health.version, 'test');
    assert.equal(health.alive, true);
    assert.ok(Array.isArray(health.journal) && health.view.sessions, 'full diagnostics');
    send(7, 'quiet', 'off');
    send(8, 'unknown');
    await platform.advance(100);
    assert.equal(view.last().quiet, false);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: the "seen" command clears the badge', async () => {
    const {platform, conductor, view} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(1000);
    assert.equal(view.last().badge.count, 1);
    platform.drop(PATHS.events, 'command-1.json', JSON.stringify({pacha: 'seen'}));
    await platform.advance(100);
    assert.equal(view.last().badge, null);
    conductor.stop();
});

test('conductor: a command left pending for too long is not run', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.events}/command-1.json`, JSON.stringify({pacha: 'test'}), T0 - 60000);
        p.put(`${PATHS.events}/command-2.json`, JSON.stringify({pacha: 'pet'}), T0 - 5000);
    });
    await platform.advance(1000);
    assert.deepEqual(kinds(view), [], 'the test from a minute ago is ignored');
    assert.ok(view.calls.includes('pet'), 'the recent command is run');
    conductor.stop();
});

function assertPlain(value, where) {
    if (value === null || typeof value === 'string' || typeof value === 'boolean')
        return;
    if (typeof value === 'number') {
        assert.ok(Number.isFinite(value), `${where}: non-finite number`);
        return;
    }
    assert.ok(typeof value === 'object', `${where}: ${typeof value}`);
    if (Array.isArray(value)) {
        value.forEach((item, index) => assertPlain(item, `${where}[${index}]`));
        return;
    }
    assert.ok([Object.prototype, null].includes(Object.getPrototypeOf(value)), `${where}: class instance`);
    for (const [key, item] of Object.entries(value))
        assertPlain(item, `${where}.${key}`);
}

test('conductor: a host reduced to the essentials is enough', async () => {
    const platform = memoryPlatform({minimal: true});
    platform.mkdir(PATHS.runtime);
    const conductor = new Conductor(platform);
    conductor.start();
    await settle();
    const [view] = platform.views;
    assert.ok(view, 'view built without a cancellation token');
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(1000);
    assert.deepEqual(kinds(view), ['permission']);
    conductor.stop();
    await settle();
    assert.equal(view.destroyed, true);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    assert.equal(platform.failures.length, 0);
});

test('conductor: without a cancellation token, whatever arrives after the stop is ignored', async () => {
    const early = memoryPlatform({minimal: true});
    const first = new Conductor(early);
    first.start();
    first.stop();
    await settle();
    assert.equal(early.views.length, 0);
    assert.equal(early.has(PATHS.events), false, 'nothing is created after the stop');
    assert.equal(first.errors, 0);

    const halted = memoryPlatform({minimal: true});
    halted.put(PATHS.stop, '');
    const stopped = new Conductor(halted);
    stopped.start();
    stopped.stop();
    await settle();
    assert.deepEqual(halted.logs, []);

    const late = memoryPlatform({minimal: true});
    late.mkdir(PATHS.runtime);
    const second = new Conductor(late);
    second.start();
    await settle();
    late.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'}));
    late.emit(PATHS.registry, '101.json', 'written');
    late.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    second.stop();
    await late.advance(5000);
    assert.equal(second.errors, 0, second.lastError ?? '');
    assert.equal(late.failures.length, 0);
    assert.equal(late.views[0].updates.length, 1, 'no view update after the stop');
});

test('conductor: everything sent to the view and the platform is made of plain values', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101, {status: 'busy'}));
        p.put(`${PATHS.status}/${A}.json`, {
            session_id: A, session_name: 'Migration', context_window: {used_percentage: 60},
            rate_limits: {five_hour: {used_percentage: 91, resets_at: (T0 + 3600000) / 1000}},
        });
    });
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    await platform.advance(3000);
    platform.drop(PATHS.config, 'settings.json', JSON.stringify({size: 144}));
    await platform.advance(1000);
    assert.ok(view.bubbles.length >= 1);
    assertPlain(view.options.settings, 'settings at construction');
    view.updates.forEach((state, index) => assertPlain(state, `state ${index}`));
    view.bubbles.forEach((bubble, index) => assertPlain(bubble, `bubble ${index}`));
    view.hidden.forEach((id, index) => assertPlain(id, `hidden bubble ${index}`));
    view.calls.filter(call => call[0] === 'applySettings').forEach(call => assertPlain(call[1], 'reloaded settings'));
    assertPlain(platform.json(PATHS.prefs) ?? {}, 'preferences');
    conductor.stop();
});

test('conductor: the view shares no object with the engine', async () => {
    const {platform, conductor, view} = await boot(platform =>
        platform.put(PATHS.userSettings, JSON.stringify({remind: {permission: [120000, 600000]}})));
    platform.drop(PATHS.events, '1.json', hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'ls'}}));
    platform.drop(PATHS.registry, '101.json', record(A, 101, {status: 'waiting', waitingFor: 'permission prompt', statusUpdatedAt: T0}));
    await platform.advance(1000);
    view.options.settings.size = 1;
    view.options.settings.remind.permission.length = 0;
    view.bubbles[0].lines.length = 0;
    view.bubbles[0].hideAt = 0;
    view.last().sessions.length = 0;
    view.last().badge.count = 99;
    platform.drop(PATHS.config, 'settings.json', JSON.stringify({bubbleMs: 7001, remind: {permission: [120000, 600000]}}));
    await platform.advance(500);
    view.calls.filter(call => call[0] === 'applySettings').pop()[1].remind.permission.length = 0;
    assert.equal(conductor.settings.size, 128);
    assert.equal(conductor.settings.remind.permission.length, 2);
    const state = conductor.engine.view(platform.time);
    assert.equal(state.sessions.length, 1);
    assert.equal(state.badge.count, 1);
    view.options.onAction({type: 'bubbleClosed'});
    await platform.advance(130000);
    assert.equal(kinds(view).filter(kind => kind === 'permission').length, 2, 'the reminder still comes out');
    assert.ok(view.bubbles[view.bubbles.length - 1].lines.length >= 1);
    conductor.stop();
});

test('conductor: the state sent to the view carries the diagnostics line', async () => {
    const {platform, conductor, view} = await boot();
    assert.equal(view.last().health, view.options.describeHealth());
    assert.match(view.last().health, /aucun événement reçu · aucune erreur/);
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    assert.match(view.last().health, /dernier événement : à l'instant/);
    conductor.stop();
});

test('conductor: a gesture that breaks the view is counted, never propagated', async () => {
    const {conductor, view} = await boot();
    view.startPlay = () => {
        throw new Error('broken game');
    };
    view.options.onAction({type: 'play'});
    conductor.action(null);
    conductor.action({type: 'unknown'});
    assert.equal(conductor.errors, 1);
    assert.equal(conductor.lastError, 'broken game');
    assert.equal(conductor.alive, true);
    conductor.stop();
    conductor.action({type: 'seenAll'});
});

test('conductor: an error reported by the view as text is counted', async () => {
    const {conductor, view} = await boot();
    view.options.onError('the window is gone');
    view.options.onError({message: 'cannot draw'});
    assert.equal(conductor.errors, 2);
    assert.equal(conductor.lastError, 'cannot draw');
    conductor.stop();
});

test('conductor: it is used only once', async () => {
    const {platform, conductor} = await boot();
    conductor.stop();
    conductor.start();
    await settle();
    assert.equal(conductor.alive, false);
    assert.equal(platform.views.length, 1);
    assert.equal(platform.stops, 1);
});

test('conductor: the state is saved two seconds after a change', async () => {
    const {platform, conductor} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(1500);
    assert.equal(platform.json(PATHS.snapshot), null);
    await platform.advance(700);
    assert.ok(platform.json(PATHS.snapshot));
    conductor.stop();
});

test('conductor: at rest, no timer runs and nothing is read', async () => {
    const {platform, conductor} = await boot();
    await platform.advance(15000);
    const wakeups = conductor.scheduler.wakeups;
    const reads = platform.reads;
    assert.equal(platform.alarms().length, 0, 'no alarm set');
    await platform.advance(3600000);
    assert.equal(conductor.scheduler.wakeups, wakeups);
    assert.equal(platform.reads, reads);
    conductor.stop();
});

test('conductor: the stop releases everything, only once', async () => {
    const {platform, conductor, view} = await boot();
    conductor.stop();
    conductor.stop();
    await settle();
    assert.equal(view.destroyed, true);
    assert.equal(conductor.view, null);
    assert.equal(conductor.engine, null);
    assert.deepEqual(platform.watched(), []);
    assert.equal(platform.alarms().length, 0);
    assert.equal(platform.stops, 1);
    assert.equal(platform.has(PATHS.marker), false);
    const health = platform.json(PATHS.health);
    assert.equal(health.alive, false);
    assert.equal(health.errors, 0);
});

function wiring(status, result = {ok: true, message: 'hooked up'}) {
    return p => {
        p.hookups = 0;
        p.setup = {
            status: () => Promise.resolve(status),
            hookup: () => {
                p.hookups++;
                return Promise.resolve(result);
            },
        };
    };
}

const lastPrefs = view => view.calls.filter(call => call[0] === 'applyPrefs').at(-1)?.[1] ?? view.options.prefs;

test('conductor: not hooked up yet, it offers to hook up', async () => {
    const {platform, conductor, view} = await boot(wiring('unhooked'));
    await platform.advance(2000);
    assert.deepEqual(kinds(view), ['hookup']);
    const bubble = view.bubbles[0];
    assert.equal(bubble.lines[0], 'Me brancher sur Claude Code ?');
    assert.deepEqual(bubble.choices.map(choice => choice.label), ['Brancher', 'Plus tard']);
    assert.deepEqual(bubble.choices.map(choice => choice.action.type), ['hookup', 'hookupLater']);
    assert.equal(lastPrefs(view).hooked, false, 'the settings page knows it too');
    assert.equal(platform.hookups, 0, 'nothing is done without an answer');
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: "Later" is kept, the question does not come back', async () => {
    const first = await boot(wiring('unhooked'));
    await first.platform.advance(2000);
    first.view.options.onAction({type: 'hookupLater'});
    await settle();
    assert.equal(first.platform.json(PATHS.prefs).hookupAsked, true);
    assert.equal(first.platform.hookups, 0);
    first.conductor.stop();

    const second = await boot(p => {
        wiring('unhooked')(p);
        p.put(PATHS.prefs, {hookupAsked: true});
    });
    await second.platform.advance(5000);
    assert.deepEqual(kinds(second.view), []);
    assert.equal(lastPrefs(second.view).hooked, false, 'the settings button stays');
    second.conductor.stop();
});

test('conductor: "Connect" hooks up, then says so', async () => {
    const {platform, conductor, view} = await boot(wiring('unhooked'));
    await platform.advance(2000);
    view.options.onAction({type: 'hookup'});
    await settle();
    await platform.advance(2000);
    assert.equal(platform.hookups, 1);
    assert.equal(platform.json(PATHS.prefs).hookupAsked, true);
    assert.equal(view.bubbles.at(-1).kind, 'hookupDone');
    assert.equal(lastPrefs(view).hooked, true);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: a refused hookup says why', async () => {
    const reason = 'unexpected settings ("hooks" does not have the shape Claude Code expects): nothing was changed.';
    const {platform, conductor, view} = await boot(wiring('unhooked', {ok: false, message: reason}));
    await platform.advance(2000);
    view.options.onAction({type: 'hookup'});
    await settle();
    await platform.advance(2000);
    const said = view.bubbles.at(-1);
    assert.equal(said.kind, 'hookupFailed');
    assert.ok(said.lines[0].includes(reason), said.lines[0]);
    assert.equal(lastPrefs(view).hooked, false);
    conductor.stop();
});

test('conductor: already hooked up, or without Claude Code, no question', async () => {
    for (const [status, hooked] of [['hooked', true], ['absent', null]]) {
        const {platform, conductor, view} = await boot(wiring(status));
        await platform.advance(5000);
        assert.deepEqual(kinds(view), [], status);
        assert.equal(lastPrefs(view).hooked, hooked, status);
        conductor.stop();
    }
});

test('conductor: an unreadable hookup status does not stop the cat', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.setup = {status: () => Promise.reject(new Error('unreadable settings')), hookup: () => Promise.resolve({ok: true})};
    });
    await platform.advance(3000);
    assert.equal(conductor.alive, true, 'it keeps running');
    assert.deepEqual(kinds(view), [], 'no question');
    assert.ok(conductor.errors >= 1, 'the error is counted');
    conductor.stop();
});

test('conductor: a reply effect goes to the platform', async () => {
    const {platform, conductor, view} = await boot(p => {
        p.replies = [];
        p.requests = {reply: (id, body) => {
            p.replies.push([id, body]);
            return Promise.resolve();
        }};
    });
    platform.put(`${PATHS.events}/1.json`, hook(A, 'PermissionRequest', {tool_name: 'Bash', tool_input: {command: 'git push'}, pacha_request: 'r1-1'}));
    platform.emit(PATHS.events, '1.json', 'written');
    await platform.advance(2000);
    assert.equal(view.bubbles.at(-1).decision.requestId, 'r1-1');
    view.options.onAction({type: 'decide', requestId: 'r1-1', value: 'allow'});
    await settle();
    assert.deepEqual(platform.replies, [['r1-1', {decision: 'allow'}]]);
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: an outdated wiring is offered at every start, even after Later', async () => {
    const first = await boot(wiring('outdated'));
    await first.platform.advance(2000);
    assert.deepEqual(kinds(first.view), ['hookupUpdate']);
    const bubble = first.view.bubbles[0];
    assert.equal(bubble.lines[0], 'Mon branchement à Claude Code doit être mis à jour pour que tu puisses valider depuis mes bulles.');
    assert.deepEqual(bubble.choices.map(choice => choice.label), ['Mettre à jour', 'Plus tard']);
    assert.deepEqual(bubble.choices.map(choice => choice.action.type), ['hookup', 'hookupLater']);
    first.view.options.onAction({type: 'hookupLater'});
    await settle();
    first.conductor.stop();

    const second = await boot(p => {
        wiring('outdated')(p);
        p.put(PATHS.prefs, {hookupAsked: true});
    });
    await second.platform.advance(2000);
    assert.deepEqual(kinds(second.view), ['hookupUpdate'], 'asked again at the next start');
    second.conductor.stop();
});

test('conductor: an outdated wiring shows in the settings', async () => {
    const {platform, conductor, view} = await boot(wiring('outdated'));
    await platform.advance(2000);
    assert.equal(lastPrefs(view).hooked, true);
    assert.equal(lastPrefs(view).outdated, true);
    view.options.onAction({type: 'hookup'});
    await settle();
    await platform.advance(2000);
    assert.equal(platform.hookups, 1);
    assert.equal(lastPrefs(view).outdated, false, 'up to date once hooked up again');
    conductor.stop();
});

test('conductor: discreet from the settings is saved and shown', async () => {
    const {platform, conductor, view} = await boot();
    assert.equal(lastPrefs(view).discreet, false);
    view.options.onAction({type: 'discreet', value: true});
    await settle();
    assert.equal(platform.json(PATHS.prefs).discreet, true);
    assert.equal(lastPrefs(view).discreet, true);
    assert.equal(conductor.engine.view(platform.time).discreet, true);
    conductor.stop();
});

const DAY = 24 * 3600 * 1000;
const named = platform => platform.json(PATHS.names);

test('conductor: a rename shows the nickname and keeps it in names.json', async () => {
    const {platform, conductor} = await boot(p => p.put(`${PATHS.registry}/101.json`, record(A, 101)));
    conductor.action({type: 'rename', sessionId: A, name: '  Boutique en ligne  '});
    await settle();
    assert.equal(sessionOf(conductor, platform, A).name, 'Boutique en ligne');
    assert.deepEqual(named(platform), {version: 1, names: {[A]: {name: 'Boutique en ligne', seenAt: platform.time}}});
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: the nicknames come back at the next start', async () => {
    const {platform, conductor} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101));
        p.put(PATHS.names, {version: 1, names: {
            [A]: {name: 'Boutique en ligne', seenAt: T0 - 29 * DAY},
            [B]: {name: 'Vieille session', seenAt: T0 - 31 * DAY},
        }});
    });
    await settle();
    assert.equal(sessionOf(conductor, platform, A).name, 'Boutique en ligne');
    assert.deepEqual(named(platform), {version: 1, names: {[A]: {name: 'Boutique en ligne', seenAt: platform.time}}});
    conductor.stop();
});

test('conductor: a rename to an empty name removes the nickname', async () => {
    const {platform, conductor} = await boot(p => p.put(`${PATHS.registry}/101.json`, record(A, 101)));
    conductor.action({type: 'rename', sessionId: A, name: 'Boutique en ligne'});
    await settle();
    conductor.action({type: 'rename', sessionId: A, name: '   '});
    await settle();
    assert.equal(sessionOf(conductor, platform, A).name, 'shop');
    assert.deepEqual(named(platform), {version: 1, names: {}});
    conductor.stop();
});

test('conductor: an invalid rename changes nothing', async () => {
    const {platform, conductor} = await boot(p => p.put(`${PATHS.registry}/101.json`, record(A, 101)));
    for (const action of [
        {type: 'rename', sessionId: A, name: 'x'.repeat(33)},
        {type: 'rename', sessionId: A, name: 'a\u0007b'},
        {type: 'rename', sessionId: A, name: 42},
        {type: 'rename', sessionId: A, name: null},
        {type: 'rename', sessionId: B, name: 'Inconnue'},
        {type: 'rename', sessionId: '../x', name: 'Mal formée'},
    ])
        conductor.action(action);
    await settle();
    assert.equal(platform.has(PATHS.names), false);
    assert.equal(sessionOf(conductor, platform, A).name, 'shop');
    assert.equal(conductor.errors, 0, conductor.lastError ?? '');
    conductor.stop();
});

test('conductor: a nickname may use thirty-two characters, accents included', async () => {
    const {platform, conductor} = await boot(p => p.put(`${PATHS.registry}/101.json`, record(A, 101)));
    const name = 'é'.repeat(32);
    conductor.action({type: 'rename', sessionId: A, name});
    await settle();
    assert.equal(sessionOf(conductor, platform, A).name, name);
    conductor.stop();
});

test('conductor: a damaged names.json is ignored', async () => {
    for (const damaged of ['{broken', JSON.stringify({version: 2}), JSON.stringify({version: 1, names: {[A]: {name: 7, seenAt: T0}}})]) {
        const {platform, conductor} = await boot(p => {
            p.put(`${PATHS.registry}/101.json`, record(A, 101));
            p.put(PATHS.names, damaged);
        });
        assert.equal(sessionOf(conductor, platform, A).name, 'shop');
        assert.equal(conductor.errors, 0, conductor.lastError ?? '');
        conductor.action({type: 'rename', sessionId: A, name: 'Boutique'});
        await settle();
        assert.deepEqual(named(platform), {version: 1, names: {[A]: {name: 'Boutique', seenAt: platform.time}}});
        conductor.stop();
    }
});

test('conductor: a names.json from a newer Pacha is left alone', async () => {
    const newer = {version: 2, names: {[A]: {name: 'Boutique', seenAt: T0, color: 'red'}}};
    const {platform, conductor} = await boot(p => {
        p.put(`${PATHS.registry}/101.json`, record(A, 101));
        p.put(PATHS.names, newer);
    });
    await settle();
    assert.deepEqual(named(platform), newer);
    conductor.stop();
});

test('conductor: a renamed session that keeps running keeps its date fresh', async () => {
    const {platform, conductor} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    conductor.action({type: 'rename', sessionId: A, name: 'Boutique'});
    await settle();
    platform.time += 2 * 3600 * 1000;
    platform.drop(PATHS.events, '2.json', hook(A, 'Stop', {}));
    await platform.advance(2500);
    assert.equal(named(platform).names[A].seenAt >= T0 + 2 * 3600 * 1000, true, JSON.stringify(named(platform)));
    platform.time += 3 * 24 * 3600 * 1000;
    conductor.stop();
    await settle();
    assert.equal(named(platform).names[A].seenAt, platform.time, JSON.stringify(named(platform)));
});

test('conductor: the end of a renamed session refreshes its date', async () => {
    const {platform, conductor} = await boot();
    platform.drop(PATHS.events, '1.json', hook(A, 'UserPromptSubmit', {prompt: 'x'}));
    await platform.advance(100);
    conductor.action({type: 'rename', sessionId: A, name: 'Boutique'});
    await settle();
    platform.time += 10 * DAY;
    platform.drop(PATHS.events, '2.json', hook(A, 'SessionEnd', {reason: 'exit'}));
    await platform.advance(100);
    assert.equal(named(platform).names[A].seenAt >= T0 + 10 * DAY, true, JSON.stringify(named(platform)));
    conductor.stop();
});
