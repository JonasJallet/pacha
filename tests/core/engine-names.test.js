// Les noms des sessions (demande de Jonas du 30/11/2026 : « les noms des sessions sont
// bizarres ») : le nom qu'il a donné, sinon le titre que Claude Code écrit dans le journal
// de la session, sinon le dossier ; le numéro du registre seulement pour distinguer deux
// sessions d'un même dossier.
import {assert, test} from './harness.js';
import {A, B, T0, newEngine, record, session} from './fixtures.js';
import {lastAiTitle} from '../../core/reader.js';

const PRIVATE = {cwd: '/home/x/Dev/private', name: 'private-79'};

test('sans titre, le dossier, sans le numéro du registre', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 101, PRIVATE), T0);
    assert.equal(session(engine, A).name, 'private');
});

test('le titre de Claude Code remplace le nom « dossier-numéro »', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 101, PRIVATE), T0);
    engine.sessionTitle(A, 'Reprise de session précédente', T0);
    assert.equal(session(engine, A).name, 'Reprise de session précédente');
});

test('deux sessions du même dossier, sans titre : le dossier et leur numéro', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 101, PRIVATE), T0);
    engine.registryRecord(record(B, 102, {cwd: '/home/x/Dev/private', name: 'private-80'}), T0);
    assert.deepEqual([A, B].map(id => session(engine, id).name), ['private 79', 'private 80']);
});

test('un nom donné à la session passe avant le titre', () => {
    const engine = newEngine();
    engine.registryRecord(record(A, 101, {...PRIVATE, name: 'Ma refonte', nameSource: 'user'}), T0);
    engine.sessionTitle(A, 'Reprise de session précédente', T0);
    assert.equal(session(engine, A).name, 'Ma refonte');
});

test('en mode discret, le dossier seul', () => {
    const engine = newEngine();
    engine.setEnvironment({discreet: true}, T0);
    engine.registryRecord(record(A, 101, PRIVATE), T0);
    engine.sessionTitle(A, 'Refonte des factures de Mme Dupont', T0);
    assert.equal(session(engine, A).name, 'private');
});

test('le titre se lit à la fin du journal : le dernier, guillemets compris', () => {
    const journal = [
        '{"type":"user","message":"bonjour"}',
        '{"type":"ai-title","aiTitle":"Premier titre","sessionId":"x"}',
        '{"type":"assistant"}',
        '{"type":"ai-title","aiTitle":"Le chat \\"poli\\" et ses sons","sessionId":"x"}',
    ].join('\n');
    assert.equal(lastAiTitle(journal), 'Le chat "poli" et ses sons');
    assert.equal(lastAiTitle('{"type":"user"}'), null);
    assert.equal(lastAiTitle('"aiTitle":"coupé au mil'), null, 'un titre coupé par la lecture de la fin ne compte pas');
});
