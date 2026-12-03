import {assert, test} from './harness.js';
import {A, B, T0, newEngine, record, session} from './fixtures.js';
import {lastAiTitle} from '../../core/reader.js';

const PRIVATE = {cwd: '/home/x/Dev/private', name: 'private-79'};

test('without a title, the folder, without the registry number', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 101, PRIVATE), T0);
    assert.equal(session(engine, A).name, 'private');
});

test('the Claude Code title replaces the "folder-number" name', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 101, PRIVATE), T0);
    engine.sessionTitle(A, 'Resume previous session', T0);
    assert.equal(session(engine, A).name, 'Resume previous session');
});

test('two sessions in the same folder, without a title: the folder and their number', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 101, PRIVATE), T0);
    engine.registryRecord(record(B, 102, {cwd: '/home/x/Dev/private', name: 'private-80'}), T0);
    assert.deepEqual([A, B].map(id => session(engine, id).name), ['private 79', 'private 80']);
});

test('a name given to the session comes before the title', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 101, {...PRIVATE, name: 'My rewrite', nameSource: 'user'}), T0);
    engine.sessionTitle(A, 'Resume previous session', T0);
    assert.equal(session(engine, A).name, 'My rewrite');
});

test('in discreet mode, the folder only', () => {
    const engine = newEngine();
    engine.setEnvironment({discreet: true}, T0);
    engine.registryRecord(record(A, 101, PRIVATE), T0);
    engine.sessionTitle(A, 'Invoice rewrite for a private client', T0);
    assert.equal(session(engine, A).name, 'private');
});

test('the title is read at the end of the journal: the last one, quotes included', () => {
    const journal = [
        '{"type":"user","message":"hello"}',
        '{"type":"ai-title","aiTitle":"First title","sessionId":"x"}',
        '{"type":"assistant"}',
        '{"type":"ai-title","aiTitle":"The \\"polite\\" cat and its sounds","sessionId":"x"}',
    ].join('\n');
    assert.equal(lastAiTitle(journal), 'The "polite" cat and its sounds');
    assert.equal(lastAiTitle('{"type":"user"}'), null);
    assert.equal(lastAiTitle('"aiTitle":"cut in the mid'), null, 'a title cut off by reading only the end does not count');
});
