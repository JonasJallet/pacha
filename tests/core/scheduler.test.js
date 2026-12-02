// Le minuteur unique : une seule alarme, armée sur la prochaine échéance, jamais répétée.
import {assert, test} from './harness.js';
import {Scheduler} from '../../core/scheduler.js';

/** Fausse horloge : note les alarmes posées et les déclenche à la demande. */
function fakeClock(start = 1000) {
    const clock = {
        time: start,
        armed: [],
        disarmed: 0,
        now: () => clock.time,
        arm(delay, fire) {
            const alarm = {delay, at: clock.time + delay, fire, active: true};
            clock.armed.push(alarm);
            return alarm;
        },
        disarm(alarm) {
            alarm.active = false;
            clock.disarmed++;
        },
        /** Alarmes encore posées. */
        active: () => clock.armed.filter(alarm => alarm.active),
        /** Avance jusqu'à l'alarme posée et la déclenche. */
        ring() {
            const [alarm] = clock.active();
            alarm.active = false;
            clock.time = Math.max(clock.time, alarm.at);
            alarm.fire();
        },
    };
    return clock;
}

function setup() {
    const clock = fakeClock();
    const errors = [];
    const scheduler = new Scheduler(error => errors.push(error), clock);
    return {clock, errors, scheduler};
}

test('minuteur : une tâche arme une seule alarme, sur son échéance', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('a', 1500, () => calls.push('a'));
    assert.equal(clock.active().length, 1);
    assert.equal(clock.active()[0].delay, 500);
    assert.equal(scheduler.has('a'), true);
    clock.ring();
    assert.deepEqual(calls, ['a']);
    assert.equal(scheduler.has('a'), false);
    assert.equal(scheduler.wakeups, 1);
    assert.equal(clock.active().length, 0, 'sans échéance, rien ne reste armé');
});

test('minuteur : plusieurs tâches, une seule alarme, réarmée sur la suivante', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('tard', 5000, () => calls.push('tard'));
    scheduler.set('tôt', 2000, () => calls.push('tôt'));
    assert.equal(clock.active().length, 1);
    assert.equal(clock.active()[0].at, 2000);
    clock.ring();
    assert.deepEqual(calls, ['tôt']);
    assert.equal(clock.active().length, 1);
    assert.equal(clock.active()[0].at, 5000);
    clock.ring();
    assert.deepEqual(calls, ['tôt', 'tard']);
    assert.equal(scheduler.wakeups, 2);
});

test('minuteur : une tâche plus tardive ne touche pas à l\'alarme déjà posée', () => {
    const {clock, scheduler} = setup();
    scheduler.set('tôt', 2000, () => {});
    scheduler.set('tard', 9000, () => {});
    assert.equal(clock.armed.length, 1, 'aucune alarme reposée pour rien');
    assert.equal(clock.disarmed, 0);
});

test('minuteur : reprogrammer une tâche remplace son échéance', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('a', 2000, () => calls.push('ancienne'));
    scheduler.set('a', 3000, () => calls.push('nouvelle'));
    assert.equal(clock.active().length, 1);
    assert.equal(clock.active()[0].at, 3000);
    clock.ring();
    assert.deepEqual(calls, ['nouvelle']);
});

test('minuteur : retirer la dernière tâche désarme l\'alarme', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('a', 2000, () => calls.push('a'));
    scheduler.clear('a');
    assert.equal(clock.active().length, 0);
    assert.equal(scheduler.has('a'), false);
    scheduler.clear('inconnue');
    assert.deepEqual(calls, []);
});

test('minuteur : une tâche qui échoue est signalée, les autres passent', () => {
    const {clock, errors, scheduler} = setup();
    const calls = [];
    scheduler.set('casse', 1500, () => {
        throw new Error('boum');
    });
    scheduler.set('suit', 1500, () => calls.push('suit'));
    clock.ring();
    assert.equal(errors.length, 1);
    assert.equal(errors[0].message, 'boum');
    assert.deepEqual(calls, ['suit']);
});

test('minuteur : une tâche peut en programmer une autre pendant qu\'elle tourne', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('a', 1500, () => {
        calls.push('a');
        scheduler.set('b', 1800, () => calls.push('b'));
    });
    clock.ring();
    assert.deepEqual(calls, ['a']);
    assert.equal(clock.active().length, 1);
    assert.equal(clock.active()[0].at, 1800);
    clock.ring();
    assert.deepEqual(calls, ['a', 'b']);
});

test('minuteur : une alarme qui sonne trop tôt ne lance rien et se réarme', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('a', 5000, () => calls.push('a'));
    const [alarm] = clock.active();
    alarm.active = false;
    clock.time = 4000;
    alarm.fire();
    assert.deepEqual(calls, []);
    assert.equal(clock.active().length, 1);
    assert.equal(clock.active()[0].at, 5000);
    clock.ring();
    assert.deepEqual(calls, ['a']);
});

test('minuteur : une échéance déjà passée est armée sans délai négatif', () => {
    const {clock, scheduler} = setup();
    scheduler.set('a', 10, () => {});
    assert.equal(clock.active()[0].delay, 0);
});

test('minuteur : détruit, il désarme tout et ne lance plus rien', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('a', 2000, () => calls.push('a'));
    scheduler.destroy();
    assert.equal(clock.active().length, 0);
    assert.equal(scheduler.has('a'), false);
    assert.deepEqual(calls, []);
});
