import type {Monitor, Trail} from '../api';
import {Camera, DECK, World, type Margins, type Vec} from './camera';
import fragment from './desk.frag?raw';
import {Tracks} from './tracks';

/** Also in desk.frag; every monitor uses two of the sixteen texture units WebGL guarantees. */
const MAX_MONITORS = 6;
const NOISE_UNIT = 2 * MAX_MONITORS;
const NOISE_SIZE = 256;
const CELL = 8;
/** Seconds until a fresh step has cooled down. */
const GLOW = 2.6;
/** More pixels than this only cost time. */
const MAX_DENSITY = 1.5;

const VERTEX = `#version 300 es
void main() {
    gl_Position = vec4(gl_VertexID == 1 ? 3 : -1, gl_VertexID == 2 ? 3 : -1, 0, 1);
}`;

interface Step {
    at: number;
    point: Vec;
    start: boolean;
}

/** Draws the monitors on a desk. Renders only while something moves. */
export class Scene {
    readonly camera: Camera;
    private readonly gl: WebGL2RenderingContext;
    private readonly pen: CanvasRenderingContext2D;
    private readonly program: WebGLProgram;
    private readonly locations = new Map<string, WebGLUniformLocation | null>();
    private world = new World([{
        place: {left: -0.5, top: -0.6, right: 0.5, bottom: -0.085, base: 'stand'},
        width_px: 16, height_px: 9, observed: 0, active_ms: 0, distance_px: 0,
    }]);
    private tracks: Tracks[] = [];
    private heat: WebGLTexture[] = [];
    private steps: Step[] = [];
    private lastPixel: {monitor: number; x: number; y: number} | undefined;
    private melt = {now: 0, goal: 0};
    private night: {now: number; goal: number};
    private lantern = 0;
    private frame = 0;
    private previous = 0;
    private readonly dark = matchMedia('(prefers-color-scheme: dark)');
    /** Called after every drawn frame. */
    onFrame?: () => void;

    constructor(private canvas: HTMLCanvasElement, private overlay: HTMLCanvasElement) {
        const gl = canvas.getContext('webgl2', {antialias: false, alpha: false, powerPreference: 'low-power'});
        if (!gl) throw new Error('WebGL2');
        this.gl = gl;
        this.pen = overlay.getContext('2d')!;
        this.program = link(gl);
        gl.useProgram(this.program);
        gl.bindVertexArray(gl.createVertexArray());
        gl.activeTexture(gl.TEXTURE0 + NOISE_UNIT);
        makeNoise(gl);
        gl.uniform1i(this.at('uNoise'), NOISE_UNIT);
        const units = [...Array(MAX_MONITORS).keys()];
        gl.uniform1iv(this.at('uTracks'), units);
        gl.uniform1iv(this.at('uHeat'), units.map(i => i + MAX_MONITORS));
        const night = this.dark.matches ? 1 : 0;
        this.night = {now: night, goal: night};
        this.dark.addEventListener('change', this.onTheme);
        this.camera = new Camera(this.world);
        this.setMonitors(this.world.monitors);
    }

    dispose() {
        cancelAnimationFrame(this.frame);
        this.dark.removeEventListener('change', this.onTheme);
        this.gl.getExtension('WEBGL_lose_context')?.loseContext();
    }

    private onTheme = () => {
        this.night.goal = this.dark.matches ? 1 : 0;
        this.invalidate();
    };

    setMonitors(monitors: Monitor[]) {
        const {gl} = this;
        for (const t of this.tracks) t.dispose();
        for (const t of this.heat) gl.deleteTexture(t);
        this.world = new World(monitors.slice(0, MAX_MONITORS));
        const shown = this.world.monitors;
        gl.activeTexture(gl.TEXTURE0);
        this.tracks = shown.map(m => new Tracks(gl, m.width_px, m.height_px));
        this.heat = shown.map(m => {
            const texture = gl.createTexture();
            gl.bindTexture(gl.TEXTURE_2D, texture);
            gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R8, Math.ceil(m.width_px / CELL), Math.ceil(m.height_px / CELL));
            for (const [name, value] of [
                [gl.TEXTURE_MIN_FILTER, gl.LINEAR],
                [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
                [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
            ]) gl.texParameteri(gl.TEXTURE_2D, name, value);
            return texture;
        });
        this.forget();
        this.camera.setWorld(this.world);
        this.invalidate();
    }

    setTracks(monitor: number, pyramid: Uint8Array) {
        this.tracks[monitor]?.replace(pyramid);
        this.invalidate();
    }

    setHeat(cells: Uint8Array) {
        const {gl} = this;
        gl.activeTexture(gl.TEXTURE0);
        gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
        let offset = 0;
        this.world.monitors.forEach((m, i) => {
            const [w, h] = [Math.ceil(m.width_px / CELL), Math.ceil(m.height_px / CELL)];
            gl.bindTexture(gl.TEXTURE_2D, this.heat[i]);
            gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RED, gl.UNSIGNED_BYTE, cells, offset);
            offset += w * h;
        });
        this.invalidate();
    }

    showHeat(on: boolean) {
        this.melt.goal = on ? 1 : 0;
        this.invalidate();
    }

    /** Untouched snow, for a replay. */
    clear() {
        for (const t of this.tracks) t.clear();
        this.forget();
        this.invalidate();
    }

    private forget() {
        this.steps = [];
        this.lastPixel = undefined;
    }

    /** Walks along recorded positions. Only glowing steps are remembered for the fresh trail. */
    walk(trail: Trail, from: number, to: number, glow: boolean) {
        const at = performance.now();
        for (let i = from; i < to; i++) {
            const pixel = {monitor: trail.monitor[i], x: trail.x[i], y: trail.y[i]};
            const point = this.world.point(pixel.monitor, pixel.x, pixel.y);
            if (!point) continue;
            const last = trail.start[i] || this.lastPixel?.monitor !== pixel.monitor ? pixel : this.lastPixel;
            this.tracks[pixel.monitor].line(last.x, last.y, pixel.x, pixel.y);
            this.lastPixel = pixel;
            if (glow) this.steps.push({at, point, start: last === pixel});
        }
        this.invalidate();
    }

    resize(margins: Margins) {
        const {clientWidth: width, clientHeight: height} = this.canvas;
        if (!width || !height) return;
        const density = Math.min(devicePixelRatio, MAX_DENSITY);
        for (const c of [this.canvas, this.overlay]) {
            c.width = Math.round(width * density);
            c.height = Math.round(height * density);
        }
        this.camera.resize(width, height, margins);
        this.invalidate();
    }

    invalidate() {
        this.frame ||= requestAnimationFrame(this.draw);
    }

    private draw = (now: number) => {
        this.frame = 0;
        const seconds = Math.min((now - this.previous) / 1000, 0.05);
        this.previous = now;

        const cold = performance.now() - GLOW * 1000;
        const firstWarm = this.steps.findIndex(s => s.at >= cold);
        const warm = firstWarm >= 0;
        // Keeps the last step: the lantern fades where it stopped.
        this.steps.splice(0, warm ? firstWarm : Math.max(0, this.steps.length - 1));

        let moving = this.camera.advance(seconds);
        const ease = (value: number, goal: number, rate: number) => {
            const next = value + (goal - value) * (1 - Math.exp(-rate * seconds));
            if (Math.abs(next - goal) < 0.002) return goal;
            moving = true;
            return next;
        };
        this.melt.now = ease(this.melt.now, this.melt.goal, 5);
        this.night.now = ease(this.night.now, this.night.goal, 5);
        this.lantern = ease(this.lantern, warm ? 1 : 0, warm ? 10 : 1.6);

        this.drawSnow();
        this.drawTrail();
        this.onFrame?.();
        if (moving || warm) this.invalidate();
    };

    private drawSnow() {
        const {gl, camera} = this;
        gl.viewport(0, 0, this.canvas.width, this.canvas.height);
        gl.activeTexture(gl.TEXTURE0);
        for (const t of this.tracks) t.upload();
        this.tracks.forEach((t, i) => {
            gl.activeTexture(gl.TEXTURE0 + i);
            gl.bindTexture(gl.TEXTURE_2D, t.texture);
            gl.activeTexture(gl.TEXTURE0 + MAX_MONITORS + i);
            gl.bindTexture(gl.TEXTURE_2D, this.heat[i]);
        });
        const {eye, forward, right, up} = camera.basis();
        gl.uniform2f(this.at('uResolution'), this.canvas.width, this.canvas.height);
        gl.uniform2fv(this.at('uShift'), camera.shift);
        gl.uniform2fv(this.at('uTan'), camera.tan);
        gl.uniform3fv(this.at('uEye'), eye);
        gl.uniform3fv(this.at('uForward'), forward);
        gl.uniform3fv(this.at('uRight'), right);
        gl.uniform3fv(this.at('uUp'), up);
        gl.uniform1i(this.at('uCount'), this.tracks.length);
        gl.uniform1f(this.at('uDesk'), this.world.desk);
        gl.uniform1fv(this.at('uLaptop'), this.world.monitors.map(m => ['stand', 'desk', 'riser'].indexOf(m.place.base)));
        gl.uniform1f(this.at('uDeck'), DECK);
        gl.uniform4fv(this.at('uRect'), this.world.rects.flat());
        gl.uniform2fv(this.at('uSize'), this.tracks.flatMap(t => [t.width, t.height]));
        gl.uniform1f(this.at('uMelt'), this.melt.now);
        gl.uniform1f(this.at('uNight'), this.night.now);
        const [x, y] = this.steps.at(-1)?.point ?? [0, 0];
        gl.uniform3f(this.at('uLantern'), x, y, this.lantern);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    /** The last seconds of movement, glowing, and the cursor itself. */
    private drawTrail() {
        const {pen, overlay} = this;
        pen.clearRect(0, 0, overlay.width, overlay.height);
        const head = this.steps.at(-1);
        if (!head || !this.lantern) return;
        const density = overlay.width / this.canvas.clientWidth;
        const place = (p: Vec) => {
            const {x, y} = this.camera.project(p);
            return [((x + 1) / 2) * overlay.width, ((1 - y) / 2) * overlay.height];
        };
        pen.lineCap = 'round';
        pen.globalCompositeOperation = this.night.now > 0.5 ? 'lighter' : 'source-over';
        const now = performance.now();
        let from = place(this.steps[0].point);
        for (const step of this.steps.slice(1)) {
            const to = place(step.point);
            const warmth = 1 - (now - step.at) / (GLOW * 1000);
            if (!step.start && warmth > 0) {
                pen.strokeStyle = `rgb(255 ${Math.round(70 + 110 * warmth)} ${Math.round(30 + 50 * warmth)} / ${warmth ** 1.5})`;
                pen.lineWidth = (1 + 2.6 * warmth) * density;
                pen.beginPath();
                pen.moveTo(from[0], from[1]);
                pen.lineTo(to[0], to[1]);
                pen.stroke();
            }
            from = to;
        }
        const [x, y] = place(head.point);
        const radius = 26 * density;
        const glow = pen.createRadialGradient(x, y, 0, x, y, radius);
        glow.addColorStop(0, `rgb(255 190 110 / ${0.75 * this.lantern})`);
        glow.addColorStop(1, 'rgb(255 120 40 / 0)');
        pen.fillStyle = glow;
        pen.fillRect(x - radius, y - radius, 2 * radius, 2 * radius);
        pen.globalCompositeOperation = 'source-over';
        pen.fillStyle = `rgb(255 246 230 / ${this.lantern})`;
        pen.beginPath();
        pen.arc(x, y, 3.2 * density, 0, 7);
        pen.fill();
    }

    /** Monitor below a window position. */
    monitorAt(ndc: [number, number]) {
        const [x, y] = this.camera.pick(ndc);
        const index = this.world.rects.findIndex(r => x >= r[0] && y >= r[1] && x <= r[2] && y <= r[3]);
        return index < 0 ? undefined : index;
    }

    private at(name: string) {
        if (!this.locations.has(name)) this.locations.set(name, this.gl.getUniformLocation(this.program, name));
        return this.locations.get(name)!;
    }
}

function link(gl: WebGL2RenderingContext) {
    const program = gl.createProgram();
    for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, fragment]] as const) {
        const shader = gl.createShader(type)!;
        gl.shaderSource(shader, source);
        gl.compileShader(shader);
        if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader) ?? 'shader');
        gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) ?? 'program');
    return program;
}

/** Repeating noise: slope of soft hills in red and green, single grains in blue. */
function makeNoise(gl: WebGL2RenderingContext) {
    const size = NOISE_SIZE;
    // Fixed seed: the snow must look the same every time.
    let seed = 7;
    const random = () => {
        seed = (seed * 48271) % 2147483647;
        return seed / 2147483647;
    };
    const height = new Float32Array(size * size);
    for (const [cells, weight] of [[4, 1], [8, 0.42], [16, 0.13], [32, 0.035], [64, 0.012]]) {
        const grid = Float32Array.from({length: cells * cells}, random);
        const at = (x: number, y: number) => grid[(y % cells) * cells + (x % cells)];
        for (let i = 0; i < height.length; i++) {
            const [x, y] = [((i % size) / size) * cells, (Math.floor(i / size) / size) * cells];
            const [cx, cy] = [Math.floor(x), Math.floor(y)];
            const smooth = (t: number) => t * t * (3 - 2 * t);
            const [fx, fy] = [smooth(x - cx), smooth(y - cy)];
            const top = at(cx, cy) * (1 - fx) + at(cx + 1, cy) * fx;
            const bottom = at(cx, cy + 1) * (1 - fx) + at(cx + 1, cy + 1) * fx;
            height[i] += weight * (top * (1 - fy) + bottom * fy);
        }
    }
    const data = new Uint8Array(size * size * 4);
    const wrap = (v: number) => (v + size) % size;
    for (let y = 0; y < size; y++) {
        for (let x = 0; x < size; x++) {
            const h = (dx: number, dy: number) => height[wrap(y + dy) * size + wrap(x + dx)];
            const slope = (d: number) => Math.max(0, Math.min(255, 128 + d * 1400));
            data.set([slope(h(1, 0) - h(-1, 0)), slope(h(0, 1) - h(0, -1)), random() * 255, 255], (y * size + x) * 4);
        }
    }
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE, data);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
}
