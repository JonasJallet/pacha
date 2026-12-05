export const YARN = {radius: 30, friction: 900, restitution: 0.5, gravity: 2500, landBounce: 0.3, stepMs: 40, rollMin: 150, rollMax: 400};

const TICK = 0.004;
const LIMIT_SECONDS = 20;
const SETTLE = 0.5;
const SLOW_LANDING = 60;

const clamp = (value, low, high) => Math.max(low, Math.min(value, high));
const tenth = value => Math.round(value * 10) / 10;

function floorAt(floors, x) {
    return floors.find(floor => x < floor.right) ?? floors[floors.length - 1];
}

function groundAt(floors, x) {
    return floorAt(floors, x)?.ground ?? 0;
}

function blocked(floors, x, y, radius, direction) {
    const edge = x + direction * radius;
    for (const floor of floors) {
        const boundary = direction > 0 ? floor.left : floor.right;
        if (!Number.isFinite(boundary))
            continue;
        const crossed = direction > 0 ? x < boundary && edge > boundary : x > boundary && edge < boundary;
        if (crossed && floor.ground > y + SETTLE)
            return boundary;
    }
    return null;
}

export function roll(from, push, ground) {
    const floors = Array.isArray(ground?.floors) && ground.floors.length > 0 ? ground.floors : [{left: -Infinity, right: Infinity, ground: 0}];
    const radius = YARN.radius * (ground?.scale ?? 1);
    const low = (ground?.left ?? 0) + radius;
    const high = Math.max(low, (ground?.right ?? low) - radius);
    let x = clamp(Number.isFinite(from?.x) ? from.x : low, low, high);
    let y = Math.max(Number.isFinite(from?.y) ? from.y : 0, groundAt(floors, x));
    const distance = Math.max(0, push?.distance ?? 0);
    let vx = (push?.direction < 0 ? -1 : 1) * Math.sqrt(2 * YARN.friction * distance);
    let vy = Math.max(0, push?.lift ?? 0);
    let bounced = false;
    const path = [[0, tenth(x), tenth(y)]];
    let next = YARN.stepMs;
    let time = 0;
    const place = value => {
        const near = clamp(tenth(value), low, high);
        if (groundAt(floors, near) === groundAt(floors, value))
            return near;
        return clamp(near > value ? Math.floor(value * 10) / 10 : Math.ceil(value * 10) / 10, low, high);
    };
    const record = () => {
        const px = place(x);
        path.push([Math.round(time * 1000), px, Math.max(tenth(y), groundAt(floors, px))]);
    };

    while (time < LIMIT_SECONDS) {
        const support = groundAt(floors, x);
        const flying = vy > 0 || y > support + 1e-9;
        if (!flying && vx === 0)
            break;
        const speed = Math.abs(vx);
        const stop = speed / YARN.friction;
        const dt = flying ? TICK : Math.min(TICK, stop);
        const travelled = dt >= stop ? speed * stop / 2 : speed * dt - YARN.friction * dt * dt / 2;
        const direction = Math.sign(vx);
        x += direction * travelled;
        const slower = Math.max(0, speed - YARN.friction * dt);
        vx = direction * slower;
        if (flying) {
            y += vy * dt - YARN.gravity * dt * dt / 2;
            vy -= YARN.gravity * dt;
        }
        if (x < low) {
            x = 2 * low - x;
            vx = -vx * YARN.restitution;
        } else if (x > high) {
            x = 2 * high - x;
            vx = -vx * YARN.restitution;
        }
        if (vx !== 0) {
            const wall = blocked(floors, x, y, radius, Math.sign(vx));
            if (wall !== null) {
                x = Math.sign(vx) > 0 ? 2 * (wall - radius) - x : 2 * (wall + radius) - x;
                vx = -vx * YARN.restitution;
            }
        }
        const under = groundAt(floors, x);
        if (y <= under) {
            y = under;
            if (vy < 0 && !bounced && -vy > SLOW_LANDING) {
                vy = -vy * YARN.landBounce;
                bounced = true;
            } else {
                vy = 0;
            }
        }
        time += dt;
        if (time * 1000 >= next - 1e-6) {
            record();
            next += YARN.stepMs;
        }
    }
    if (path[path.length - 1][0] !== Math.round(time * 1000))
        record();
    const last = path[path.length - 1];
    last[2] = groundAt(floors, last[1]);
    return {path, end: {x: last[1], y: last[2]}};
}
