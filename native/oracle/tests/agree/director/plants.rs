const ROUND_HALF_AWAY: &str =
    "const round = Math.round; Math.round = value => value < 0 ? -round(-value) : round(value);";

const LATER_STRICTLY_BEFORE: &str = "director.Director.prototype._later = function (time, run, at, tag = null) { if (time < at) run(at); else this._queue.push({at: time, run, tag}); };";

const LATE_BOUNDARY_EXCLUSIVE: &str = r"
director.Director.prototype.tick = function (at) {
    if (this._game && at >= this._gameEnd() && this._stopGame(at))
        this._resolve(at);
    if (this._petUntil !== null && at >= this._petUntil) {
        this._petUntil = null;
        if (this._calmAt !== null)
            this._calmAt = at;
        this._resolve(at);
    }
    const doze = this._dozeAt();
    if (doze !== null && at >= doze)
        this._resolve(at);
    for (let guard = 0; guard < 200; guard++) {
        const due = this._queue.findIndex(item => item.at <= at);
        if (due < 0)
            break;
        const [item] = this._queue.splice(due, 1);
        item.run(at);
    }
    for (const [name, time] of [...this._timers]) {
        if (time > at)
            continue;
        if (at - time < 2000)
            this._idle(name, at);
        this._timers.set(name, at + this._interval(name));
    }
};
";

const TIMER_MOVED_TO_THE_END: &str = r"
director.Director.prototype.tick = function (at) {
    if (this._game && at >= this._gameEnd() && this._stopGame(at))
        this._resolve(at);
    if (this._petUntil !== null && at >= this._petUntil) {
        this._petUntil = null;
        if (this._calmAt !== null)
            this._calmAt = at;
        this._resolve(at);
    }
    const doze = this._dozeAt();
    if (doze !== null && at >= doze)
        this._resolve(at);
    for (let guard = 0; guard < 200; guard++) {
        const due = this._queue.findIndex(item => item.at <= at);
        if (due < 0)
            break;
        const [item] = this._queue.splice(due, 1);
        item.run(at);
    }
    for (const [name, time] of [...this._timers]) {
        if (time > at)
            continue;
        if (at - time <= 2000)
            this._idle(name, at);
        this._timers.delete(name);
        this._timers.set(name, at + this._interval(name));
    }
};
";

const FLOOR_EDGE_INCLUSIVE: &str = "director.Director.prototype._floor = function (x) { const floors = this._active().floors; return floors.find(floor => x <= floor.right) ?? floors[floors.length - 1]; };";

const BUBBLE_WITHOUT_RESTART: &str = "const resolve = director.Director.prototype._resolve; director.Director.prototype._resolve = function (at) { return resolve.call(this, at, false); };";

const SWAT_DRAWS_ITS_LIFT: &str = r"
director.Director.prototype._yarnSwat = function (at) {
    const yarn = this._yarn;
    yarn.phase = 'swat';
    const side = yarn.right ? 1 : -1;
    this._strike('stand', 0.14, 'out');
    this._play('swat');
    this._later(at + 140, time => {
        const lifted = this._random() < 0.3;
        const amount = 250 + this._random() * (500 - 250);
        const lift = lifted ? amount : 0;
        this._rollBall({x: yarn.ball.x, y: yarn.ball.y}, this._away(yarn.ball.x, side), time, lift);
        this._later(time + 300, next => this._yarnNext(next), time, 'game');
    }, at, 'game');
};
";

pub(super) const PLANTS: &[(&str, &str)] = &[
    ("round half away from zero", ROUND_HALF_AWAY),
    ("later strictly before", LATER_STRICTLY_BEFORE),
    ("late boundary exclusive", LATE_BOUNDARY_EXCLUSIVE),
    ("timer moved to the end", TIMER_MOVED_TO_THE_END),
    ("floor edge inclusive", FLOOR_EDGE_INCLUSIVE),
    ("bubble without restart", BUBBLE_WITHOUT_RESTART),
    ("swat draws its lift every time", SWAT_DRAWS_ITS_LIFT),
];
