export const ESTIMATED = 128;
export const OBSERVED = 255;

interface Level {
    width: number;
    height: number;
    data: Uint8Array;
    /** Changed area not yet on the GPU: left, top, right, bottom. */
    changed?: [number, number, number, number];
}

/** One monitor's map with its mipmaps, kept in memory so that new steps can be added in place. */
export class Tracks {
    readonly texture: WebGLTexture;
    private levels: Level[] = [];

    constructor(private gl: WebGL2RenderingContext, readonly width: number, readonly height: number) {
        this.texture = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, this.texture);
        let [w, h] = [width, height];
        for (;;) {
            this.levels.push({width: w, height: h, data: new Uint8Array(w * h)});
            if (w === 1 && h === 1) break;
            [w, h] = [Math.max(1, w >> 1), Math.max(1, h >> 1)];
        }
        gl.texStorage2D(gl.TEXTURE_2D, this.levels.length, gl.R8, width, height);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    }

    replace(pyramid: Uint8Array) {
        let offset = 0;
        for (const level of this.levels) {
            const size = level.width * level.height;
            level.data.set(pyramid.subarray(offset, offset + size));
            level.changed = [0, 0, level.width, level.height];
            offset += size;
        }
    }

    clear() {
        for (const level of this.levels) {
            level.data.fill(0);
            level.changed = [0, 0, level.width, level.height];
        }
    }

    line(x0: number, y0: number, x1: number, y1: number) {
        const steps = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0));
        for (let i = 1; i < steps; i++) {
            this.mark(Math.round(x0 + ((x1 - x0) * i) / steps), Math.round(y0 + ((y1 - y0) * i) / steps), ESTIMATED);
        }
        this.mark(x1, y1, OBSERVED);
    }

    private mark(x: number, y: number, value: number) {
        for (const level of this.levels) {
            const lx = Math.min(x, level.width - 1);
            const ly = Math.min(y, level.height - 1);
            const index = ly * level.width + lx;
            // Coarser levels hold at least the same value.
            if (level.data[index] >= value) return;
            level.data[index] = value;
            const c = level.changed;
            if (c) {
                c[0] = Math.min(c[0], lx);
                c[1] = Math.min(c[1], ly);
                c[2] = Math.max(c[2], lx + 1);
                c[3] = Math.max(c[3], ly + 1);
            } else {
                level.changed = [lx, ly, lx + 1, ly + 1];
            }
            x >>= 1;
            y >>= 1;
        }
    }

    upload() {
        const {gl} = this;
        this.levels.forEach((level, i) => {
            if (!level.changed) return;
            const [left, top, right, bottom] = level.changed;
            level.changed = undefined;
            gl.bindTexture(gl.TEXTURE_2D, this.texture);
            gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
            gl.pixelStorei(gl.UNPACK_ROW_LENGTH, level.width);
            gl.texSubImage2D(gl.TEXTURE_2D, i, left, top, right - left, bottom - top, gl.RED, gl.UNSIGNED_BYTE,
                level.data, top * level.width + left);
            gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0);
        });
    }

    dispose() {
        this.gl.deleteTexture(this.texture);
    }
}
