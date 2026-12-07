import {assert, test} from './harness.js';
import {Engine} from '../../core/engine.js';
import {A, B, C, PHRASES, REMINDERS, SETTINGS, T0, advance, bubbles, hook, newEngine, record} from './fixtures.js';

const PERMISSION = {tool: 'Bash', toolDetail: 'npm run build'};
const WAITING = {status: 'waiting', waitingFor: 'dialog open'};

function hidden(effects) {
    return effects.filter(e => e.type === 'hideBubble').map(e => e.id);
}

test('a permission produces a bubble after the grouping delay', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    assert.equal(bubbles(engine.drainEffects()).length, 0);
    assert.equal(engine.nextDeadline(), T0 + SETTINGS.settleMs);
    const shown = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.equal(shown.length, 1);
    assert.equal(shown[0].kind, 'permission');
    assert.equal(shown[0].sessionId, A);
    assert.match(shown[0].lines[0], /test/);
    assert.equal(shown[0].lines[1], '« Bash : npm run build »');
    assert.equal(shown[0].actions, true);
});

test('a detail that is too long is cut in the bubble', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'x'.repeat(300)}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.ok(bubble.lines[1].length <= 96, `length ${bubble.lines[1].length}`);
});

test('the bubble goes away by itself after its duration', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.deepEqual(hidden(advance(engine, bubble.hideAt)), [bubble.id]);
});

test('the display duration grows with the text and stays bounded', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    const shownFor = bubble.hideAt - (T0 + SETTINGS.settleMs);
    assert.ok(shownFor > SETTINGS.bubbleMs && shownFor <= SETTINGS.bubbleMaxMs, `duration ${shownFor}`);
});

test('one bubble at a time: the next one waits for the first one to end', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0);
    const first = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.equal(first.length, 1);
    assert.equal(first[0].sessionId, A);
    assert.equal(bubbles(advance(engine, first[0].hideAt + SETTINGS.gapMs - 1)).length, 0);
    const second = bubbles(advance(engine, first[0].hideAt + SETTINGS.gapMs));
    assert.equal(second.length, 1);
    assert.equal(second[0].sessionId, B);
});

test('a permission interrupts the bubble of an end of turn', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    const [done] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0 + 1000);
    const effects = advance(engine, T0 + 1000 + SETTINGS.settleMs);
    assert.deepEqual(hidden(effects), [done.id]);
    assert.equal(bubbles(effects)[0].kind, 'permission');
});

test('several ends of turn arriving together give a single bubble', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Done.'}), T0 + 100);
    engine.hookEvent(hook(C, 'Stop', {lastMessage: 'Done.'}), T0 + 200);
    const shown = bubbles(advance(engine, T0 + 60000));
    assert.equal(shown.length, 1);
    assert.equal(shown[0].kind, 'doneMany');
    assert.match(shown[0].lines[0], /^3 sessions ont fini/);
    assert.equal(shown[0].lines.length, 1);
});

test('a single end of turn quotes the last sentence of the session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'I fixed it. Everything is green.'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.equal(bubble.kind, 'done');
    assert.equal(bubble.lines[1], '« Everything is green. »');
});

test('an end of turn with background tasks says so', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'The build is running.', backgroundTasks: 2}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    assert.match(bubble.lines[0], /2 tâche\(s\) de fond/);
});

test('an end of turn while agents still run in the background shows no bubble, the last one does', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Three searches are running.', backgroundAgents: 3}), T0 + 60000);
    assert.deepEqual(bubbles(advance(engine, T0 + 60000 + 10 * SETTINGS.settleMs)), []);
    const later = T0 + 600000;
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Here is the study. It is complete.'}), later);
    const [bubble] = bubbles(advance(engine, later + SETTINGS.settleMs));
    assert.equal(bubble.kind, 'done');
    assert.equal(bubble.lines[1], '« It is complete. »');
});

test('a permission confirmed by the registry is reminded twice, no more', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    const shown = bubbles(advance(engine, T0 + 4 * 3600000));
    assert.deepEqual(shown.map(b => b.stage), [0, 1, 2]);
    assert.match(shown[1].lines[0], /2 min/);
    assert.equal(shown[1].sticky, true);
    assert.equal(shown[0].sticky, false);
});

test('a permission the registry does not confirm is not reminded', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    assert.equal(bubbles(advance(engine, T0 + 4 * 3600000)).length, 1);
});

test('a question is reminded without needing a confirmation', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Shall we go on?'}), T0);
    const shown = bubbles(advance(engine, T0 + REMINDERS.remind.question[0] + 1000));
    assert.deepEqual(shown.map(b => `${b.kind}.${b.stage}`), ['question.0', 'question.1']);
    assert.match(shown[1].lines[0], /5 min/);
});

test('marking as seen removes the bubble and stops the reminders', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Shall we go on?'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.action({type: 'seen', sessionId: A}, T0 + 2000);
    assert.deepEqual(hidden(engine.drainEffects()), [bubble.id]);
    assert.equal(bubbles(advance(engine, T0 + 4 * 3600000)).length, 0);
});

test('resuming work removes the current bubble', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 + 3000}), T0 + 3000);
    assert.deepEqual(hidden(engine.drainEffects()), [bubble.id]);
});

test('closing the bubble by hand makes room for the next one', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + SETTINGS.settleMs);
    engine.action({type: 'bubbleClosed'}, T0 + 1000);
    const next = bubbles(advance(engine, T0 + 1000 + SETTINGS.gapMs));
    assert.equal(next.length, 1);
    assert.equal(next[0].sessionId, B);
});

test('in quiet mode no bubble comes out, but the badge counts', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    assert.equal(bubbles(advance(engine, T0 + 30000)).length, 0);
    assert.equal(engine.view(T0 + 30000).badge.count, 1);
    assert.equal(engine.stats().bubblesMuted, 1);
});

test('when quiet mode ends, what is still waiting is announced', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + 60000);
    engine.setEnvironment({quiet: false}, T0 + 60000);
    const shown = bubbles(advance(engine, T0 + 62000));
    assert.deepEqual(shown.map(b => b.kind), ['permission']);
});

test('when quiet mode ends, a past end of turn is no longer announced', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    advance(engine, T0 + 60000);
    engine.setEnvironment({quiet: false}, T0 + 60000);
    assert.equal(bubbles(advance(engine, T0 + 120000)).length, 0);
});

test('in discreet mode the bubble carries no word from the session', () => {
    const engine = newEngine();
    engine.setEnvironment({discreet: true}, T0);
    engine.registryRecord(record(A, 111), T0);
    engine.hookEvent(hook(A, 'UserPromptSubmit', {title: 'Invoice migration'}), T0);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0 + 100);
    const [bubble] = bubbles(advance(engine, T0 + 5000));
    assert.equal(bubble.lines.length, 1);
    assert.match(bubble.lines[0], /test/);
    assert.ok(!/Invoice|npm/.test(bubble.lines.join(' ')));
});

test('when nobody is waiting anymore after a queue of several sessions, the cat says nothing', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + 2000);
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    engine.registryRecord(record(B, 222, {status: 'busy', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    const shown = bubbles(advance(engine, T0 + 60000));
    assert.deepEqual(shown.map(b => b.kind), [], '"Nobody is waiting for you anymore": no need to say it');
});

test('a single session that was waiting does not trigger a party', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + 2000);
    engine.registryRecord(record(A, 111, {status: 'busy', statusUpdatedAt: T0 + 5000}), T0 + 5000);
    assert.equal(bubbles(advance(engine, T0 + 60000)).length, 0);
});

test('back from an absence, no summary: each alert gets its bubble, once, and ends of turn stay silent', () => {
    const engine = newEngine();
    engine.beginReplay();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0 - 600000);
    engine.hookEvent(hook(B, 'PermissionRequest', PERMISSION), T0 - 300000);
    engine.hookEvent(hook(C, 'StopFailure', {error: 'server_error'}), T0 - 200000);
    engine.endReplay(T0);
    const shown = bubbles(advance(engine, T0 + 3600000));
    assert.deepEqual(shown.map(b => `${b.kind}.${b.stage}`), ['permission.0', 'failed.0']);
});

test('back from an absence with nothing new, the cat stays silent', () => {
    const engine = newEngine();
    engine.beginReplay();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0 - 1000);
    engine.endReplay(T0);
    assert.equal(bubbles(advance(engine, T0 + 30000)).length, 0);
});

test('the test command produces a bubble right away', () => {
    const engine = newEngine();
    engine.command('test', T0);
    assert.deepEqual(bubbles(engine.drainEffects()).map(b => b.kind), ['test']);
});

test('the hello command produces a bubble', () => {
    const engine = newEngine();
    engine.command('hello', T0);
    assert.deepEqual(bubbles(advance(engine, T0 + 2000)).map(b => b.kind), ['hello']);
});

test('petting shows no bubble', () => {
    const engine = newEngine();
    for (const at of [T0, T0 + 500, T0 + 4000, T0 + 9000, T0 + 20000])
        engine.action({type: 'pet'}, at);
    assert.equal(bubbles(advance(engine, T0 + 30000)).length, 0);
});

test('the end of a laser game shows no bubble', () => {
    const engine = newEngine();
    engine.command('playEnd', T0, {n: 3});
    assert.equal(bubbles(advance(engine, T0 + 5000)).length, 0);
});

test('petting during an alert counts as "seen"', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.action({type: 'pet'}, T0 + 2000);
    assert.deepEqual(hidden(engine.drainEffects()), [bubble.id]);
    assert.equal(engine.view(T0 + 2000).badge, null);
});

test('the journal keeps the reason for each bubble, without the words of the session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + SETTINGS.settleMs);
    const journal = engine.journal();
    assert.ok(journal.some(entry => entry.what === 'bubble' && entry.kind === 'permission'));
    assert.ok(!JSON.stringify(journal).includes('npm run build'));
});

test('the journal stays bounded', () => {
    const engine = newEngine();
    for (let i = 0; i < 1000; i++)
        engine.hookEvent(hook(A, i % 2 ? 'Stop' : 'UserPromptSubmit', {lastMessage: 'Done.'}), T0 + i);
    assert.ok(engine.journal().length <= 200, `size ${engine.journal().length}`);
});

test('the counters follow the events received and the bubbles shown', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + SETTINGS.settleMs);
    assert.equal(engine.stats().events, 1);
    assert.equal(engine.stats().bubblesShown, 1);
});

test('with nothing to do, the engine has no deadline', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.drainEffects();
    assert.equal(engine.nextDeadline(), null);
});

test('turning on discreet mode removes the current bubble, which quotes the session', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    engine.setEnvironment({discreet: true}, T0 + 2000);
    assert.deepEqual(hidden(engine.drainEffects()), [bubble.id]);
});

test('in quiet mode, a session idle for a long time does not keep the engine running', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 8 * 3600000}), T0);
    engine.drainEffects();
    let wakeups = 0;
    for (let next = engine.nextDeadline(); next !== null && next <= T0 + 3600000 && wakeups < 50; next = engine.nextDeadline()) {
        engine.tick(next);
        wakeups++;
    }
    assert.ok(wakeups <= 2, `${wakeups} wakeups in one hour`);
});

test('when quiet mode ends, sessions idle for a long time are reported', () => {
    const engine = newEngine();
    engine.setEnvironment({quiet: true}, T0);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 8 * 3600000}), T0);
    advance(engine, T0 + 60000);
    engine.setEnvironment({quiet: false}, T0 + 60000);
    assert.deepEqual(bubbles(advance(engine, T0 + 70000)).map(b => b.kind), ['forgotten']);
});

test('a second permission request in the same turn is announced, even after "seen"', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'npm test'}), T0);
    advance(engine, T0 + 2000);
    engine.action({type: 'seen', sessionId: A}, T0 + 3000);
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'git push --force'}), T0 + 30000);
    const shown = bubbles(advance(engine, T0 + 40000));
    assert.equal(shown.length, 1);
    assert.equal(shown[0].lines[1], '« Bash : git push --force »');
    assert.deepEqual(engine.view(T0 + 40000).badge, {count: 1, tone: 'urgent'});
});

test('the same permission request repeated later counts as a new request', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    advance(engine, T0 + 2000);
    engine.action({type: 'seen', sessionId: A}, T0 + 3000);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0 + 30000);
    assert.equal(bubbles(advance(engine, T0 + 40000)).length, 1);
});

test('a second permission request keeps the registry confirmation for its reminders', () => {
    const engine = newEngine(REMINDERS);
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'npm test'}), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    advance(engine, T0 + 2000);
    engine.hookEvent(hook(A, 'PermissionRequest', {tool: 'Bash', toolDetail: 'git push'}), T0 + 30000);
    const shown = bubbles(advance(engine, T0 + 30000 + REMINDERS.remind.permission[0] + 2000));
    assert.deepEqual(shown.map(b => b.stage), [0, 1]);
});

test('an event arriving after its session ended does not bring it back', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.hookEvent(hook(A, 'SessionEnd', {reason: 'other'}), T0 + 1000);
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0 + 1050);
    assert.equal(engine.view(T0 + 2000).sessions.length, 0);
    assert.equal(bubbles(advance(engine, T0 + 10000)).length, 0);
});

test('a session that goes away asks for its files to be forgotten', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'UserPromptSubmit'), T0);
    engine.drainEffects();
    engine.hookEvent(hook(A, 'SessionEnd', {reason: 'other'}), T0 + 1000);
    assert.ok(engine.drainEffects().some(e => e.type === 'forget' && e.sessionId === A));
});

test('a phrase given as plain text is said in full', () => {
    const engine = new Engine({settings: SETTINGS, phrases: {...PHRASES, polite: {...PHRASES.polite, test: 'All is well.'}}});
    engine.command('test', T0);
    assert.equal(bubbles(engine.drainEffects())[0].lines[0], 'All is well.');
});

test('an empty list of phrases falls back to the sober tone', () => {
    const engine = new Engine({settings: SETTINGS, phrases: {...PHRASES, polite: {...PHRASES.polite, test: []}}});
    engine.command('test', T0);
    assert.equal(bubbles(engine.drainEffects())[0].lines[0], 'Essai réussi.');
});

test('a refused permission gives no more reminders', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    advance(engine, T0 + 5000);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 + 20000}), T0 + 20000);
    const later = bubbles(advance(engine, T0 + 4 * 3600000)).map(b => b.kind);
    assert.ok(!later.includes('permission'), later.join(','));
});

test('a permission requested while the screen was locked and confirmed by the registry counts on return', () => {
    const engine = newEngine();
    engine.beginReplay();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0 - 3600000);
    engine.registryRecord(record(B, 222, {status: 'idle', statusUpdatedAt: T0 - 7200000}), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 - 3600000 + 50}), T0);
    engine.endReplay(T0);
    const shown = bubbles(advance(engine, T0 + 30000));
    assert.deepEqual(shown.map(b => b.kind), ['permission']);
    assert.deepEqual(engine.view(T0 + 30000).badge, {count: 1, tone: 'urgent'});
});

test('after a long stop, an old question the user has answered since is no longer announced', () => {
    const engine = newEngine();
    engine.beginReplay();
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Shall we go on?'}), T0 - 3 * 3600000);
    engine.registryRecord(record(A, 111, {status: 'idle', statusUpdatedAt: T0 - 2 * 3600000}), T0);
    engine.endReplay(T0);
    const shown = bubbles(advance(engine, T0 + 30000));
    assert.ok(!shown.some(b => /t'attend/.test(b.lines[0]) || b.kind === 'question'), shown.map(b => b.lines[0]).join(' | '));
    assert.equal(engine.view(T0 + 30000).badge, null);
});

test('more reminders than planned phrases reuse the last phrase', () => {
    const engine = newEngine({remind: {permission: [60000, 120000, 300000, 600000], question: [], failed: []}});
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    const shown = bubbles(advance(engine, T0 + 3600000));
    assert.deepEqual(shown.map(b => b.stage), [0, 1, 2, 3, 4]);
    for (const bubble of shown)
        assert.ok(!/permission\.\d/.test(bubble.lines[0]), bubble.lines[0]);
});

function shownDone(engine) {
    engine.hookEvent(hook(A, 'Stop', {lastMessage: 'Done.'}), T0);
    const [bubble] = bubbles(advance(engine, T0 + SETTINGS.settleMs));
    return {bubble, at: T0 + SETTINGS.settleMs};
}

test('a bubble stays for the set duration', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: 5000}, T0);
    const {bubble, at} = shownDone(engine);
    assert.deepEqual(hidden(advance(engine, at + 4900)), []);
    assert.deepEqual(hidden(advance(engine, at + 5100)), [bubble.id]);
});

test('an alert also follows the set duration, its badge stays', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: 5000}, T0);
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    const at = T0 + SETTINGS.settleMs;
    const [bubble] = bubbles(advance(engine, at));
    assert.deepEqual(hidden(advance(engine, at + 5100)), [bubble.id]);
    assert.ok(engine.view(at + 5100).badge !== null, 'the badge stays');
});

test('"Never": the bubble stays', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: null}, T0);
    const {at} = shownDone(engine);
    assert.deepEqual(hidden(advance(engine, at + 600000)), []);
});

test('the pointer on the bubble pauses the countdown', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: 5000}, T0);
    const {bubble, at} = shownDone(engine);
    advance(engine, at + 3000);
    engine.action({type: 'bubbleHover', on: true}, at + 3000);
    assert.deepEqual(hidden(advance(engine, at + 20000)), [], 'not while under the pointer');
    engine.action({type: 'bubbleHover', on: false}, at + 20000);
    assert.deepEqual(hidden(advance(engine, at + 24900)), []);
    assert.deepEqual(hidden(advance(engine, at + 25100)), [bubble.id], 'a full duration after the pointer leaves');
});

test('changing the duration keeps the deadline of the bubble shown', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: 5000}, T0);
    const {bubble, at} = shownDone(engine);
    engine.setEnvironment({closeMs: 60000}, at + 1000);
    assert.deepEqual(hidden(advance(engine, at + 5100)), [bubble.id]);
});

test('with "Never", the bubble sent to the view stays valid JSON', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: null}, T0);
    const {bubble} = shownDone(engine);
    assert.equal(JSON.parse(JSON.stringify(bubble)).hideAt, null);
});

test('"Never": the next bubble replaces it, except under the pointer', () => {
    const engine = newEngine();
    engine.setEnvironment({closeMs: null}, T0);
    const {bubble, at} = shownDone(engine);
    engine.action({type: 'bubbleHover', on: true}, at + 1000);
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Done too.'}), at + 1000);
    let effects = advance(engine, at + 30000);
    assert.deepEqual(hidden(effects), [], 'not while it is being read');
    engine.action({type: 'bubbleHover', on: false}, at + 30000);
    effects = advance(engine, at + 30000 + SETTINGS.gapMs + SETTINGS.settleMs + 100);
    assert.deepEqual(hidden(effects), [bubble.id]);
    assert.deepEqual(bubbles(effects).map(next => next.kind), ['done']);
});

test('by default, an alert is said only once: no reminder', () => {
    const engine = newEngine();
    engine.hookEvent(hook(A, 'PermissionRequest', PERMISSION), T0);
    engine.registryRecord(record(A, 111, {...WAITING, statusUpdatedAt: T0 + 10}), T0 + 10);
    engine.hookEvent(hook(B, 'Stop', {lastMessage: 'Shall we go on?'}), T0 + 20);
    engine.hookEvent(hook(C, 'StopFailure', {error: 'server_error'}), T0 + 30);
    const shown = bubbles(advance(engine, T0 + 3 * 3600000)).map(b => `${b.kind}.${b.stage}`);
    assert.deepEqual(shown.sort(), ['failed.0', 'permission.0', 'question.0']);
});
