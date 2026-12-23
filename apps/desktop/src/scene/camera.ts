import type {Monitor} from '../api';

export type Vec = [number, number, number];

/** Front of the screens in world units; the same value is in desk.frag. */
export const SLAB = 0.014;
const TAN = Math.tan((14 * Math.PI) / 180);
/** The overview looks from slightly above and from the left. */
const PITCH = 0.17;
const YAW = -0.3;
/** Depth of a laptop's keyboard as a share of its width. */
export const DECK = 0.66;
/** Smallest visible height in monitor pixels. */
const CLOSEST = 24;

/** Free space around the map in CSS pixels. */
export interface Margins {
    top: number;
    right: number;
    bottom: number;
    left: number;
}

type Rect = [number, number, number, number];

interface Pose {
    x: number;
    y: number;
    distance: number;
    /** 1 is the overview from the side, 0 looks straight at the screens. */
    slant: number;
}

/** The displays in their real sizes, standing on a desk that is about one unit wide. */
export class World {
    readonly rects: Rect[];
    /** Height of the desk; y runs down. */
    readonly desk: number;
    /** World size of the finest monitor pixel. */
    readonly pixel: number;
    /** Everything the overview must show. */
    readonly outline: Vec[];

    constructor(readonly monitors: Monitor[]) {
        // Half the height lies above the origin.
        this.desk = -Math.min(...monitors.map(m => m.place.top)) / 2;
        this.rects = monitors.map(({place: p}) => [p.left, p.top + this.desk, p.right, p.bottom + this.desk]);
        this.pixel = Math.min(...monitors.map(m => (m.place.right - m.place.left) / m.width_px));
        this.outline = this.rects.flatMap((r, i) => {
            const front = monitors[i].place.base === 'stand' ? 0.055 : (r[2] - r[0]) * DECK;
            return [...corners(r), [r[0], this.desk, front] as Vec, [r[2], this.desk, front] as Vec];
        });
    }

    /** Centre of a monitor pixel on its screen. */
    point(monitor: number, x: number, y: number): Vec | undefined {
        const rect = this.rects[monitor];
        const m = this.monitors[monitor];
        if (!rect || x >= m.width_px || y >= m.height_px) return;
        return [
            rect[0] + ((x + 0.5) / m.width_px) * (rect[2] - rect[0]),
            rect[1] + ((y + 0.5) / m.height_px) * (rect[3] - rect[1]),
            SLAB,
        ];
    }
}

const corners = (r: Rect): Vec[] => [[r[0], r[1], SLAB], [r[2], r[1], SLAB], [r[0], r[3], SLAB], [r[2], r[3], SLAB]];

export class Camera {
    private pose: Pose = {x: 0, y: 0, distance: 3, slant: 0};
    private goal: Pose = this.pose;
    private rate = 3;
    private overview = 3;
    private home: number | undefined;
    private free = false;
    private aspect = 1;
    /** Offset of the free area's centre from the window's centre. */
    shift: [number, number] = [0, 0];
    private reach: [number, number] = [1, 1];
    private readonly still = matchMedia('(prefers-reduced-motion: reduce)');

    constructor(private world: World) {}

    setWorld(world: World) {
        this.world = world;
        this.show(undefined);
    }

    resize(width: number, height: number, margins: Margins) {
        this.aspect = width / height;
        const across = (width - margins.left - margins.right) / width;
        const down = (height - margins.top - margins.bottom) / height;
        this.reach = [Math.max(across, 0.1), Math.max(down, 0.1)];
        this.shift = [(margins.left - margins.right) / width, (margins.bottom - margins.top) / height];
        if (!this.free) this.show(this.home, this.rate);
    }

    /** Frames one monitor, or all of them. */
    show(monitor: number | undefined, rate = 4.5) {
        this.home = monitor;
        this.free = false;
        this.rate = rate;
        const all = this.fit(this.world.outline, 1);
        this.overview = all.distance;
        const rect = monitor === undefined ? undefined : this.world.rects[monitor];
        this.goal = rect ? this.fit(corners(rect), 0) : all;
    }

    zoom(factor: number, ndc: [number, number]) {
        const anchor = this.pick(ndc, this.goal);
        const closest = (CLOSEST * this.world.pixel) / (2 * TAN);
        const distance = Math.min(this.overview * 1.15, Math.max(closest, this.goal.distance * factor));
        // The view levels out on the way in, so pixels end up square.
        const slant = Math.min(1, Math.max(0, (distance / this.overview - 0.4) / 0.6));
        this.goal = {...this.goal, distance, slant};
        const moved = this.pick(ndc, this.goal);
        this.moveBy(anchor[0] - moved[0], anchor[1] - moved[1], 16);
    }

    drag(from: [number, number], to: [number, number]) {
        const a = this.pick(from, this.goal);
        const b = this.pick(to, this.goal);
        this.moveBy(a[0] - b[0], a[1] - b[1], 30);
    }

    /** Moves by a share of the visible height. */
    step(dx: number, dy: number) {
        const size = this.goal.distance * TAN * 2;
        this.moveBy(dx * size, dy * size, 12);
    }

    private moveBy(dx: number, dy: number, rate: number) {
        const limit = (v: number) => Math.max(-0.55, Math.min(0.55, v));
        // Never below the desk.
        const y = Math.min(limit(this.goal.y + dy), this.world.desk - 0.02);
        this.goal = {...this.goal, x: limit(this.goal.x + dx), y};
        this.rate = rate;
        this.free = true;
    }

    /** Advances the movement; false once it has arrived. */
    advance(seconds: number) {
        const share = this.still.matches ? 1 : 1 - Math.exp(-this.rate * seconds);
        const {pose, goal} = this;
        const mix = (a: number, b: number) => a + (b - a) * share;
        const next = {
            x: mix(pose.x, goal.x),
            y: mix(pose.y, goal.y),
            // Equal steps in distance look slower far away; equal ratios look even.
            distance: Math.exp(mix(Math.log(pose.distance), Math.log(goal.distance))),
            slant: mix(pose.slant, goal.slant),
        };
        const left = Math.hypot(next.x - goal.x, next.y - goal.y) / goal.distance
            + Math.abs(next.distance / goal.distance - 1) + Math.abs(next.slant - goal.slant);
        this.pose = left < 2e-4 ? goal : next;
        return this.pose !== goal;
    }

    get tan(): [number, number] {
        return [TAN * this.aspect, TAN];
    }

    basis(pose = this.pose) {
        const pitch = PITCH * pose.slant;
        const yaw = YAW * pose.slant;
        const back: Vec = [Math.sin(yaw) * Math.cos(pitch), -Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
        const forward: Vec = [-back[0], -back[1], -back[2]];
        const right: Vec = [Math.cos(yaw), 0, -Math.sin(yaw)];
        const up: Vec = [
            forward[1] * right[2] - forward[2] * right[1],
            forward[2] * right[0] - forward[0] * right[2],
            forward[0] * right[1] - forward[1] * right[0],
        ];
        const eye: Vec = [
            pose.x + back[0] * pose.distance,
            pose.y + back[1] * pose.distance,
            SLAB + back[2] * pose.distance,
        ];
        return {eye, forward, right, up};
    }

    /** Window position from -1 to 1, and the size of a world unit there. */
    project(p: Vec, pose = this.pose) {
        const {eye, forward, right, up} = this.basis(pose);
        const v: Vec = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
        const depth = dot(v, forward);
        return {
            x: dot(v, right) / (depth * TAN * this.aspect) + this.shift[0],
            y: dot(v, up) / (depth * TAN) + this.shift[1],
            size: 1 / (depth * TAN),
        };
    }

    /** Point in the plane of the screens below a window position. */
    pick(ndc: [number, number], pose = this.pose): [number, number] {
        const {eye, forward, right, up} = this.basis(pose);
        const a = (ndc[0] - this.shift[0]) * TAN * this.aspect;
        const b = (ndc[1] - this.shift[1]) * TAN;
        const ray = [0, 1, 2].map(i => forward[i] + a * right[i] + b * up[i]);
        const t = (SLAB - eye[2]) / ray[2];
        return [eye[0] + ray[0] * t, eye[1] + ray[1] * t];
    }

    /** Closest view with all points inside the free area. */
    private fit(points: Vec[], slant: number): Pose {
        const middle = (axis: 0 | 1) => {
            const values = points.map(p => p[axis]);
            return (Math.min(...values) + Math.max(...values)) / 2;
        };
        const pose = {x: middle(0), y: middle(1), distance: 60, slant};
        const bounds = (distance: number) => {
            const seen = points.map(p => this.project(p, {...pose, distance}));
            const range = (values: number[]) => [Math.min(...values), Math.max(...values)];
            return {
                x: range(seen.map(p => p.x - this.shift[0])),
                y: range(seen.map(p => p.y - this.shift[1])),
                ahead: seen.every(p => p.size > 0),
            };
        };
        // Perspective moves the middle, so centring and approaching alternate.
        for (let round = 0; round < 4; round++) {
            let [near, far] = [0.05, 60];
            for (let i = 0; i < 40; i++) {
                const distance = (near + far) / 2;
                const {x, y, ahead} = bounds(distance);
                const fits = ahead && x[1] - x[0] <= 2 * this.reach[0] && y[1] - y[0] <= 2 * this.reach[1];
                if (fits) far = distance;
                else near = distance;
            }
            pose.distance = far;
            const {x, y} = bounds(far);
            pose.x += ((x[0] + x[1]) / 2) * far * TAN * this.aspect;
            pose.y -= ((y[0] + y[1]) / 2) * far * TAN;
        }
        return pose;
    }
}

const dot = (a: Vec, b: Vec) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
