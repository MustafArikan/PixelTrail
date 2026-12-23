import {useEffect, useMemo, useRef, useState, type RefObject} from 'react';
import type {Trail} from './api';
import type {Scene} from './scene/scene';
import {formatTime, t} from './text';

const SPEEDS = [1, 5, 20, 60];
/** Rests longer than this are shortened when skipping. */
const REST_MS = 1500;
const BINS = 180;

interface Props {
    trail: Trail;
    scene: RefObject<Scene | null>;
    onClose: () => void;
}

/** Walks a recorded day again on untouched snow. */
export function Replay({trail, scene, onClose}: Props) {
    const end = trail.time[trail.length - 1];
    const [playing, setPlaying] = useState(true);
    const [speed, setSpeed] = useState(20);
    const [skip, setSkip] = useState(true);
    const [shown, setShown] = useState(0);
    // Changes every frame, so it lives outside React.
    const clock = useRef({time: 0, next: 0});

    /** Shows the state at a time; going back starts over. */
    const seek = (time: number, glow: boolean) => {
        const c = clock.current;
        if (time < c.time) {
            scene.current?.clear();
            c.next = 0;
        }
        let to = c.next;
        while (to < trail.length && trail.time[to] <= time) to++;
        scene.current?.walk(trail, c.next, to, glow);
        clock.current = {time, next: to};
    };

    useEffect(() => {
        scene.current?.clear();
        clock.current = {time: 0, next: 0};
    }, [trail]);

    useEffect(() => {
        if (!playing) return;
        let frame = 0;
        let previous = performance.now();
        let shownAt = 0;
        const tick = (now: number) => {
            let time = clock.current.time + Math.min(now - previous, 100) * speed;
            previous = now;
            const upcoming = trail.time[clock.current.next];
            if (skip && upcoming - time > REST_MS) time = upcoming - REST_MS / 3;
            seek(Math.min(time, end), true);
            if (now - shownAt > 60 || time >= end) {
                shownAt = now;
                setShown(clock.current.time);
            }
            if (time >= end) setPlaying(false);
            else frame = requestAnimationFrame(tick);
        };
        frame = requestAnimationFrame(tick);
        return () => cancelAnimationFrame(frame);
    }, [trail, playing, speed, skip]);

    const profile = useMemo(() => elevation(trail, end), [trail, end]);
    const progress = end ? (100 * shown) / end : 100;

    return (
        <section className="replay" aria-label={t.replay}>
            <div className="profile">
                <svg viewBox={`0 0 ${BINS - 1} 100`} preserveAspectRatio="none" aria-hidden="true">
                    <path d={profile} />
                    <path d={profile} className="walked" style={{clipPath: `inset(0 ${100 - progress}% 0 0)`}} />
                </svg>
                <span className="pole" style={{left: `${progress}%`}} />
                <input
                    type="range"
                    min={0}
                    max={end}
                    value={shown}
                    aria-label={t.position}
                    aria-valuetext={formatTime(trail.base + shown)}
                    onChange={e => {
                        seek(Number(e.target.value), false);
                        setShown(clock.current.time);
                    }}
                />
            </div>
            <div className="transport">
                <button
                    className="primary"
                    onClick={() => {
                        if (!playing && clock.current.time >= end) seek(0, false);
                        setPlaying(!playing);
                    }}
                >
                    {playing ? t.pause : t.play}
                </button>
                <output>{formatTime(trail.base + shown)}</output>
                <fieldset>
                    <legend>{t.speed}</legend>
                    {SPEEDS.map(s => (
                        <label key={s}>
                            <input type="radio" name="speed" checked={s === speed} onChange={() => setSpeed(s)} />
                            {s}×
                        </label>
                    ))}
                </fieldset>
                <label className="check">
                    <input type="checkbox" checked={skip} onChange={e => setSkip(e.target.checked)} />
                    {t.skipRests}
                </label>
                <button className="plain" onClick={onClose}>{t.closeReplay}</button>
            </div>
        </section>
    );
}

/** The day as a trail profile: the more movement, the higher the ground. */
function elevation(trail: Trail, end: number) {
    const bins = new Float64Array(BINS);
    for (let i = 1; i < trail.length; i++) {
        if (trail.start[i] || trail.monitor[i] !== trail.monitor[i - 1]) continue;
        const bin = Math.min(BINS - 1, Math.floor((trail.time[i] / (end || 1)) * BINS));
        bins[bin] += Math.hypot(trail.x[i] - trail.x[i - 1], trail.y[i] - trail.y[i - 1]);
    }
    const peak = Math.max(...bins, 1);
    const points = Array.from(bins, (v, x) => `${x},${(96 - 88 * Math.sqrt(v / peak)).toFixed(1)}`);
    return `M0,100L${points.join('L')}L${BINS - 1},100Z`;
}
