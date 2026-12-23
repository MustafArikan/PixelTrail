#version 300 es
precision highp float;
precision highp int;

// The monitors on a desk, seen in their real arrangement. Each screen shows a snowfield into
// which the cursor carved its tracks. x runs right, y down, z towards the viewer.

const int MAX_MONITORS = 6;
// Front of the screens; the same value is in camera.ts.
const float SLAB = 0.014;
const float WALL = -0.16;
const float BEZEL = 0.007;
const float CORNER = 0.007;

uniform vec2 uResolution;
uniform vec2 uShift;
uniform vec2 uTan;
uniform vec3 uEye, uForward, uRight, uUp;
uniform int uCount;
uniform float uDesk;
uniform vec4 uRect[MAX_MONITORS];
// 0 monitor, 1 laptop on the desk, 2 laptop whose back is lifted by a stand. Its keyboard is uDeck times its width deep.
uniform float uLaptop[MAX_MONITORS];
uniform float uDeck;
uniform vec2 uSize[MAX_MONITORS];
uniform sampler2D uTracks[MAX_MONITORS];
uniform sampler2D uHeat[MAX_MONITORS];
uniform sampler2D uNoise;
uniform float uMelt;
uniform float uNight;
// World position of the live cursor and its brightness.
uniform vec3 uLantern;

out vec4 color;

const vec3 SUN = normalize(vec3(-0.62, -0.5, 0.42));
// Light in the room.
const vec3 LAMP = normalize(vec3(-0.35, -0.55, 0.75));
const vec3 EMBER = vec3(1.0, 0.5, 0.2);

vec3 theme(vec3 day, vec3 night) {
    return mix(day, night, uNight);
}

// GLSL ES allows only constant indices into sampler arrays.
float trackAt(int i, vec2 uv, float lod) {
    switch (i) {
        case 0: return textureLod(uTracks[0], uv, lod).r;
        case 1: return textureLod(uTracks[1], uv, lod).r;
        case 2: return textureLod(uTracks[2], uv, lod).r;
        case 3: return textureLod(uTracks[3], uv, lod).r;
        case 4: return textureLod(uTracks[4], uv, lod).r;
        default: return textureLod(uTracks[5], uv, lod).r;
    }
}

float heatAt(int i, vec2 uv) {
    switch (i) {
        case 0: return texture(uHeat[0], uv).r;
        case 1: return texture(uHeat[1], uv).r;
        case 2: return texture(uHeat[2], uv).r;
        case 3: return texture(uHeat[3], uv).r;
        case 4: return texture(uHeat[4], uv).r;
        default: return texture(uHeat[5], uv).r;
    }
}

// Pixels keep their square shape when magnified, with sloped instead of blurred walls.
float carved(int i, vec2 uv, float level) {
    vec2 size = max(floor(uSize[i] / exp2(level)), 1.0);
    vec2 at = uv * size - 0.5;
    vec2 cell = floor(at);
    vec2 inside = smoothstep(0.22, 0.78, at - cell);
    return trackAt(i, (cell + inside + 0.5) / size, level);
}

float depthAt(int i, vec2 uv, float lod) {
    float fine = floor(lod);
    float value = mix(carved(i, uv, fine), carved(i, uv, fine + 1.0), lod - fine);
    return pow(value, 1.25);
}

// Explicit level: neighbouring screen pixels may belong to different surfaces.
vec4 noise(vec2 at, float footprint) {
    return textureLod(uNoise, at, log2(max(footprint * 256.0, 1.0)));
}

// Slope of wind-blown drifts, large and small.
vec2 drift(vec2 p, float pixel) {
    vec2 broad = noise(p * 0.8, pixel * 0.8).rg - 0.5;
    vec2 fine = noise(p * 4.3 + 0.37, pixel * 4.3).rg - 0.5;
    return broad * 0.30 + fine * 0.09;
}

float rectDistance(vec2 p, vec4 r, float radius) {
    vec2 q = abs(p - (r.xy + r.zw) * 0.5) - (r.zw - r.xy) * 0.5 + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

vec4 housing(int i) {
    return uRect[i] + vec4(-BEZEL, -BEZEL, BEZEL, BEZEL * 1.4);
}

// Seen from above, x and z: a laptop's lower half.
vec4 keyboard(int i) {
    return vec4(uRect[i].x - BEZEL, 0.0, uRect[i].z + BEZEL, (uRect[i].z - uRect[i].x) * uDeck);
}

// Underside of the keyboard at the hinge.
float hinge(int i) {
    return uLaptop[i] > 1.5 ? uRect[i].w + 0.0165 : uDesk - 0.0015;
}

// Sine and cosine of the keyboard's slope; its front edge always lies on the desk.
vec2 slope(int i) {
    float s = (uDesk - 0.0015 - hinge(i)) / keyboard(i).w;
    return vec2(s, sqrt(1.0 - s * s));
}

// Into the keyboard's own frame, where it lies flat, and back.
vec3 level(vec3 v, vec2 a) {
    return vec3(v.x, v.y * a.y - v.z * a.x, v.y * a.x + v.z * a.y);
}

vec3 tilt(vec3 v, vec2 a) {
    return level(v, vec2(-a.x, a.y));
}

// Seen from above, x and z: what touches the desk.
vec4 foot(int i) {
    float width = uRect[i].z - uRect[i].x;
    if (uLaptop[i] > 1.5) {
        float center = (uRect[i].x + uRect[i].z) * 0.5;
        return vec4(center - width * 0.27, -0.02, center + width * 0.27, 0.09);
    }
    if (uLaptop[i] > 0.5) return keyboard(i);
    float middle = (uRect[i].x + uRect[i].z) * 0.5;
    float reach = (uRect[i].z - uRect[i].x) * 0.17;
    return vec4(middle - reach, -0.05, middle + reach, 0.055);
}

vec3 lit(vec3 normal) {
    float light = max(dot(normal, SUN), 0.0);
    vec3 shade = theme(vec3(0.50, 0.65, 0.80), vec3(0.035, 0.065, 0.115));
    vec3 bright = theme(vec3(1.0, 1.0, 1.0), vec3(0.30, 0.40, 0.55));
    return mix(shade, bright, smoothstep(0.0, 0.92, light * 1.42));
}

vec3 lantern(vec3 p, vec3 normal) {
    vec3 toward = vec3(uLantern.xy, SLAB + 0.02) - p;
    float reach = dot(toward, toward);
    float facing = max(dot(normal, normalize(toward)), 0.0);
    float strength = mix(0.35, 1.1, uNight) * uLantern.z;
    return EMBER * strength * facing / (1.0 + reach * 420.0);
}

vec3 screenLight() {
    return theme(vec3(0.90, 0.94, 0.98), vec3(0.27, 0.37, 0.52));
}

vec3 wall(vec3 p, float pixel) {
    vec3 paint = theme(vec3(0.80, 0.865, 0.915), vec3(0.036, 0.055, 0.092));
    paint *= 1.05 - 0.17 * length(p.xy - vec2(-0.5, -0.45));
    paint *= 1.0 + 0.03 * (noise(p.xy * 5.0, pixel * 5.0).r - 0.5);
    vec2 toLamp = LAMP.xy / LAMP.z * -WALL;
    float shadow = 0.0;
    vec3 glow = vec3(0.0);
    for (int i = 0; i < uCount; i++) {
        shadow = max(shadow, 1.0 - smoothstep(-0.03, 0.055, rectDistance(p.xy + toLamp, housing(i), CORNER)));
        glow += screenLight() * exp(-max(rectDistance(p.xy, housing(i), CORNER), 0.0) * 7.0);
    }
    paint *= 1.0 - shadow * mix(0.20, 0.35, uNight);
    paint += glow * 0.30 * uNight;
    return paint * (1.0 - 0.25 * exp((p.y - uDesk) * 22.0));
}

vec3 desk(vec3 p, vec3 ray, float pixel) {
    // Pale ash by day, walnut by night; the grain runs along the desk.
    float grain = noise(vec2(p.x * 0.35, p.z * 5.0), pixel * 5.0).g + 0.5 * noise(vec2(p.x * 1.1, p.z * 17.0), pixel * 17.0).r;
    vec3 wood = theme(vec3(0.835, 0.765, 0.68), vec3(0.085, 0.066, 0.058));
    wood *= 1.0 + 0.22 * (grain - 0.75);

    float shadow = 0.0;
    float contact = 0.0;
    float mirrored = 0.0;
    float glow = 0.0;
    vec3 up = normalize(vec3(ray.x, -ray.y, ray.z));
    for (int i = 0; i < uCount; i++) {
        contact = max(contact, exp(-max(rectDistance(p.xz, foot(i), 0.012), 0.0) * 55.0));
        if (uLaptop[i] > 1.5) {
            vec4 k = keyboard(i);
            k.w *= slope(i).y;
            contact = max(contact, exp(-max(rectDistance(p.xz, vec4(k.x, k.w - 0.004, k.z, k.w), 0.0), 0.0) * 55.0));
            shadow = max(shadow, 2.0 * (1.0 - smoothstep(-0.03, 0.03, rectDistance(p.xz - vec2(0.015, 0.0), k, 0.0))));
        }
        if (p.z < 0.0) {
            vec2 at = p.xy - LAMP.xy / LAMP.z * p.z;
            shadow = max(shadow, 1.0 - smoothstep(-0.03, 0.05, rectDistance(at, housing(i), CORNER)));
        }
        // Satin finish: the screens' reflection blurs with their height above the desk.
        float travel = (SLAB - p.z) / up.z;
        if (travel > 0.0) {
            vec2 at = p.xy + up.xy * travel;
            float blur = 0.012 + 0.22 * (uDesk - at.y);
            float seen = 1.0 - smoothstep(-blur, blur, rectDistance(at, uRect[i], 0.0));
            mirrored = max(mirrored, seen * exp(-3.0 * (uDesk - at.y)));
        }
        vec2 beside = vec2(max(max(uRect[i].x - p.x, p.x - uRect[i].z), 0.0), p.z - SLAB);
        glow += exp(-length(beside) * 5.0) * smoothstep(-0.05, 0.06, p.z);
    }
    wood *= 1.0 - max(shadow * 0.22, contact * 0.42);
    wood += screenLight() * wood * glow * 1.6 * uNight;
    float grazing = pow(1.0 - abs(up.y), 3.0);
    wood = mix(wood, screenLight(), mirrored * grazing * mix(0.30, 0.42, uNight));
    return wood * (1.0 - 0.25 * exp((WALL - p.z) * 22.0));
}

vec3 screen(int i, vec3 p, float pixel) {
    vec4 r = uRect[i];
    vec2 extent = r.zw - r.xy;
    vec2 uv = (p.xy - r.xy) / extent;
    float texels = uSize[i].x / extent.x;
    vec2 slope = drift(p.xy * 1.3 + 5.0, pixel * 1.3) * 0.6;

    // Tracks: one texel of the chosen level covers about two screen pixels.
    float lod = max(log2(pixel * texels * 1.9), 0.0);
    vec2 texel = exp2(lod) / uSize[i];
    vec2 e = texel * 0.5;
    float depth = depthAt(i, uv, lod);
    vec2 wall = vec2(
        depthAt(i, uv + vec2(e.x, 0.0), lod) - depthAt(i, uv - vec2(e.x, 0.0), lod),
        depthAt(i, uv + vec2(0.0, e.y), lod) - depthAt(i, uv - vec2(0.0, e.y), lod));

    // Heat: snow melts into hollows.
    vec2 cell = 8.0 / uSize[i];
    float melt = heatAt(i, uv);
    vec2 bowl = vec2(
        heatAt(i, uv + vec2(cell.x, 0.0)) - heatAt(i, uv - vec2(cell.x, 0.0)),
        heatAt(i, uv + vec2(0.0, cell.y)) - heatAt(i, uv - vec2(0.0, cell.y)));

    slope += mix(wall * 1.5, bowl * 1.7, uMelt);

    vec3 normal = normalize(vec3(slope, 1.0));
    vec3 snow = lit(normal);

    vec3 packed = theme(vec3(0.05, 0.17, 0.22), vec3(1.0, 0.80, 0.52));
    vec3 guessed = theme(vec3(0.36, 0.55, 0.70), vec3(0.47, 0.60, 0.80));
    float walked = smoothstep(0.42, 0.85, depth);
    vec3 trodden = mix(guessed, packed, walked);
    vec3 tracks = mix(snow, trodden, smoothstep(0.05, 0.42, depth) * mix(0.72, 0.94, walked));

    vec3 cool = theme(vec3(0.55, 0.77, 0.86), vec3(0.10, 0.36, 0.46));
    vec3 deep = theme(vec3(0.02, 0.22, 0.31), vec3(0.80, 0.98, 1.0));
    vec3 water = mix(cool, deep, smoothstep(0.35, 1.0, melt));
    vec3 thaw = mix(snow, water * mix(0.72, 1.15, length(snow) / 1.8), smoothstep(0.06, 0.5, melt));
    // Contour lines, as on a trail map.
    float height = melt * 9.0;
    float away = abs(fract(height - 0.5) - 0.5) / max(4.5 * length(bowl / cell / extent) * pixel, 1e-4);
    float contour = (1.0 - smoothstep(0.4, 1.3, away)) * smoothstep(0.08, 0.16, melt);
    thaw = mix(thaw, theme(vec3(0.02, 0.20, 0.28), vec3(0.75, 0.95, 1.0)), contour * 0.34);

    vec3 result = mix(tracks, thaw, uMelt);
    float glint = noise(p.xy * 23.0, pixel * 23.0).b;
    // Grains sparkle only while they are smaller than a screen pixel.
    result += pow(glint, 24.0) * 0.5 * smoothstep(0.5, 1.0, pixel * 23.0 * 256.0) * (1.0 - depth) * (1.0 - melt * uMelt);
    result += lantern(p, normal) * (0.35 + result);
    // A window's soft reflection in the glass.
    float sheen = smoothstep(0.02, 0.0, abs(uv.x + uv.y * 0.55 - 0.62) - 0.16) * (1.0 - uv.y);
    return result + sheen * theme(vec3(0.028), vec3(0.012, 0.016, 0.024));
}

vec3 metal(vec3 base, vec3 normal, vec3 ray) {
    float light = max(dot(normal, LAMP), 0.0);
    float gloss = pow(max(dot(reflect(normalize(ray), normal), LAMP), 0.0), 24.0);
    return base * (0.42 + 0.68 * light) + gloss * theme(vec3(0.16), vec3(0.05, 0.06, 0.08));
}

vec3 graphite() {
    return theme(vec3(0.125, 0.135, 0.155), vec3(0.040, 0.047, 0.062));
}

const int ON_WALL = 0;
const int ON_DESK = 1;
const int ON_SCREEN = 2;
const int ON_BEZEL = 3;
const int ON_SIDE = 4;
const int ON_STAND = 5;
const int ON_DECK = 6;
// Thickness of a laptop's lower half.
const float BASE = 0.007;

// Rounded rectangle with a one-pixel edge.
float plate(vec2 p, vec4 r, float radius, float pixel) {
    return 1.0 - smoothstep(-0.5, 0.5, rectDistance(p, r, radius) / pixel);
}

vec3 deck(int i, vec3 p, vec3 normal, vec3 ray, float pixel) {
    vec3 shell = metal(theme(vec3(0.66, 0.69, 0.73), vec3(0.11, 0.135, 0.18)), normal, ray);
    vec2 a = slope(i);
    p = level(p - vec3(0.0, hinge(i), 0.0), a);
    normal = level(normal, a);
    ray = level(ray, a);
    if (normal.y > -0.5) return shell;
    vec4 f = keyboard(i);
    vec2 size = f.zw - f.xy;
    // The pixel footprint is stretched by the flat view.
    float soft = pixel / max(abs(normalize(ray).y), 0.15);
    vec4 well = vec4(f.xy + size * vec2(0.055, 0.12), f.xy + size * vec2(0.945, 0.60));
    vec2 key = (well.zw - well.xy) / vec2(15.0, 5.0);
    vec2 row = floor((p.xz - well.xy) / key);
    float wide = step(3.5, row.y) * step(4.0, row.x) * step(row.x, 9.0);
    vec2 inside = p.xz - well.xy - row * key;
    vec4 cap = vec4(key * 0.08, key * 0.92);
    float keys = wide > 0.5 ? step(key.y * 0.08, inside.y) * step(inside.y, key.y * 0.92) : plate(inside, cap, key.x * 0.14, soft);
    keys *= plate(p.xz, well, 0.0, pixel);
    vec4 pad = vec4(f.xy + size * vec2(0.33, 0.67), f.xy + size * vec2(0.67, 0.95));
    float touch = plate(p.xz, pad, 0.004, soft);
    shell *= 1.0 - 0.07 * touch;
    shell = mix(shell, graphite() * 1.15, keys);
    // The screen shines on the keys.
    return shell + screenLight() * mix(0.05, 0.13, uNight) * exp(-(p.z - f.y) * 9.0);
}

struct Hit {
    int part;
    int monitor;
    vec3 normal;
    float distance;
    vec3 ray;
};

void take(inout Hit hit, int part, int monitor, vec3 normal, float t) {
    if (t > 0.0 && t < hit.distance) hit = Hit(part, monitor, normal, t, hit.ray);
}

void box(inout Hit hit, int part, int monitor, vec3 low, vec3 high, vec3 origin, vec2 a) {
    vec3 eye = level(uEye - origin, a);
    vec3 ray = level(hit.ray, a);
    vec3 near = (low - eye) / ray;
    vec3 far = (high - eye) / ray;
    vec3 enter = min(near, far);
    vec3 leave = max(near, far);
    float t = max(max(enter.x, enter.y), enter.z);
    if (t > min(min(leave.x, leave.y), leave.z)) return;
    // Exactly on an edge two sides match.
    vec3 normal = normalize(-sign(ray) * vec3(t == enter.x, t == enter.y, t == enter.z));
    take(hit, part, monitor, tilt(normal, a), t);
}

void box(inout Hit hit, int part, int monitor, vec3 low, vec3 high) {
    box(hit, part, monitor, low, high, vec3(0.0), vec2(0.0, 1.0));
}

void body(inout Hit hit, int i) {
    vec4 r = housing(i);
    float t = (SLAB - uEye.z) / hit.ray.z;
    vec2 at = uEye.xy + hit.ray.xy * t;
    float d = rectDistance(at, r, CORNER);
    if (d <= 0.0) {
        bool lit = rectDistance(at, uRect[i], 0.0) <= 0.0;
        take(hit, lit ? ON_SCREEN : ON_BEZEL, i, vec3(0.0, 0.0, 1.0), t);
        return;
    }
    // Beside the front: follow the ray until it meets the rounded side or passes the back.
    float back = -uEye.z / hit.ray.z;
    float speed = max(length(hit.ray.xy), 1e-4);
    for (int k = 0; k < 10 && t < back; k++) {
        t += d / speed;
        at = uEye.xy + hit.ray.xy * t;
        d = rectDistance(at, r, CORNER);
        if (d < 1e-4) {
            const vec2 e = vec2(1e-4, 0.0);
            vec2 out2 = vec2(rectDistance(at + e.xy, r, CORNER) - rectDistance(at - e.xy, r, CORNER),
                rectDistance(at + e.yx, r, CORNER) - rectDistance(at - e.yx, r, CORNER));
            if (t < back) take(hit, ON_SIDE, i, vec3(normalize(out2), 0.0), t);
            return;
        }
    }
}

Hit trace(vec2 at) {
    vec2 ndc = at / uResolution * 2.0 - 1.0 - uShift;
    vec3 ray = uForward + ndc.x * uTan.x * uRight + ndc.y * uTan.y * uUp;
    Hit hit = Hit(ON_WALL, -1, vec3(0.0, 0.0, 1.0), (WALL - uEye.z) / ray.z, ray);
    take(hit, ON_DESK, -1, vec3(0.0, -1.0, 0.0), (uDesk - uEye.y) / ray.y);
    for (int i = 0; i < uCount; i++) {
        body(hit, i);
        vec4 f = foot(i);
        if (uLaptop[i] > 0.5) {
            vec4 k = keyboard(i);
            float under = hinge(i);
            if (uLaptop[i] > 1.5) {
                float center = (f.x + f.z) * 0.5;
                float post = (f.z - f.x) * 0.35;
                box(hit, ON_STAND, i, vec3(f.x, uDesk - 0.004, f.y), vec3(f.z, uDesk, f.w));
                box(hit, ON_STAND, i, vec3(center - post, under + 0.009, 0.012), vec3(center + post, uDesk, 0.024));
            }
            box(hit, ON_DECK, i, vec3(k.x, 0.0015 - BASE, k.y), vec3(k.z, 0.0, k.w), vec3(0.0, under, 0.0), slope(i));
            continue;
        }
        float middle = (f.x + f.z) * 0.5;
        float neck = (f.z - f.x) * 0.13;
        box(hit, ON_STAND, i, vec3(f.x, uDesk - 0.005, f.y), vec3(f.z, uDesk, f.w));
        box(hit, ON_STAND, i, vec3(middle - neck, (uRect[i].y + uRect[i].w) * 0.5, -0.022), vec3(middle + neck, uDesk, -0.010));
    }
    return hit;
}

vec3 shade(Hit hit) {
    vec3 p = uEye + hit.ray * hit.distance;
    // World size of one screen pixel at this distance.
    float pixel = hit.distance * 2.0 * uTan.y / uResolution.y;
    switch (hit.part) {
        case ON_WALL: return wall(p, pixel);
        case ON_DESK: return desk(p, hit.ray, pixel);
        case ON_SCREEN: return screen(hit.monitor, p, pixel);
        case ON_BEZEL: {
            // A bevel catches the light along the outer edge.
            float rim = smoothstep(-0.0016, 0.0, rectDistance(p.xy, housing(hit.monitor), CORNER));
            return graphite() * (0.62 + rim * 1.3);
        }
        case ON_DECK: return deck(hit.monitor, p, hit.normal, hit.ray, pixel);
        case ON_SIDE: return metal(graphite() * 1.5, hit.normal, hit.ray);
        default: {
            // The screen shades the stand behind it.
            float shaded = hit.normal.z > 0.5 ? smoothstep(0.0, 0.05, p.y - uRect[hit.monitor].w) : 1.0;
            vec3 aluminium = theme(vec3(0.72, 0.75, 0.79), vec3(0.13, 0.16, 0.21));
            return metal(aluminium, hit.normal, hit.ray) * mix(0.55, 1.0, shaded);
        }
    }
}

void main() {
    Hit center = trace(gl_FragCoord.xy);
    vec3 result = shade(center);
    // Four samples, but only where two surfaces meet.
    Hit corners[4];
    bool edge = false;
    for (int i = 0; i < 4; i++) {
        vec2 offset = i == 0 ? vec2(-0.13, -0.38) : i == 1 ? vec2(0.38, -0.13) : i == 2 ? vec2(0.13, 0.38) : vec2(-0.38, 0.13);
        corners[i] = trace(gl_FragCoord.xy + offset);
        edge = edge || corners[i].part != center.part || corners[i].monitor != center.monitor
            || dot(corners[i].normal, center.normal) < 0.9;
    }
    if (edge) {
        result = vec3(0.0);
        for (int i = 0; i < 4; i++) result += shade(corners[i]) * 0.25;
    }
    // Hides banding in the smooth areas.
    float grain = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
    color = vec4(result + grain / 200.0, 1.0);
}
