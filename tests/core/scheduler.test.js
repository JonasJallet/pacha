import {assert, test} from './harness.js';
import {Scheduler} from '../../core/scheduler.js';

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
        active: () => clock.armed.filter(alarm => alarm.active),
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

test('scheduler: a task arms a single alarm, at its deadline', () => {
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
    assert.equal(clock.active().length, 0, 'with no deadline left, nothing stays armed');
});

test('scheduler: several tasks, a single alarm, rearmed for the next one', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('late', 5000, () => calls.push('late'));
    scheduler.set('early', 2000, () => calls.push('early'));
    assert.equal(clock.active().length, 1);
    assert.equal(clock.active()[0].at, 2000);
    clock.ring();
    assert.deepEqual(calls, ['early']);
    assert.equal(clock.active().length, 1);
    assert.equal(clock.active()[0].at, 5000);
    clock.ring();
    assert.deepEqual(calls, ['early', 'late']);
    assert.equal(scheduler.wakeups, 2);
});

test('scheduler: a later task leaves the armed alarm alone', () => {
    const {clock, scheduler} = setup();
    scheduler.set('early', 2000, () => {});
    scheduler.set('late', 9000, () => {});
    assert.equal(clock.armed.length, 1, 'no alarm rearmed for nothing');
    assert.equal(clock.disarmed, 0);
});

test('scheduler: rescheduling a task replaces its deadline', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('a', 2000, () => calls.push('old'));
    scheduler.set('a', 3000, () => calls.push('new'));
    assert.equal(clock.active().length, 1);
    assert.equal(clock.active()[0].at, 3000);
    clock.ring();
    assert.deepEqual(calls, ['new']);
});

test('scheduler: clearing the last task disarms the alarm', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('a', 2000, () => calls.push('a'));
    scheduler.clear('a');
    assert.equal(clock.active().length, 0);
    assert.equal(scheduler.has('a'), false);
    scheduler.clear('unknown');
    assert.deepEqual(calls, []);
});

test('scheduler: a failing task is reported, the others still run', () => {
    const {clock, errors, scheduler} = setup();
    const calls = [];
    scheduler.set('broken', 1500, () => {
        throw new Error('boom');
    });
    scheduler.set('next', 1500, () => calls.push('next'));
    clock.ring();
    assert.equal(errors.length, 1);
    assert.equal(errors[0].message, 'boom');
    assert.deepEqual(calls, ['next']);
});

test('scheduler: a task can schedule another one while it runs', () => {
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

test('scheduler: an alarm that rings too early runs nothing and rearms', () => {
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

test('scheduler: a deadline already past is armed without a negative delay', () => {
    const {clock, scheduler} = setup();
    scheduler.set('a', 10, () => {});
    assert.equal(clock.active()[0].delay, 0);
});

test('scheduler: once destroyed, it disarms everything and runs nothing more', () => {
    const {clock, scheduler} = setup();
    const calls = [];
    scheduler.set('a', 2000, () => calls.push('a'));
    scheduler.destroy();
    assert.equal(clock.active().length, 0);
    assert.equal(scheduler.has('a'), false);
    assert.deepEqual(calls, []);
});
