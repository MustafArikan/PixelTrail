import {useCallback, useEffect, useRef, useState} from 'react';
import {getToday, openMap, startTracking, stopTracking, type Today} from './api';
import {formatDuration, formatLarge, formatShare, t} from './text';

const REFRESH_MS = 1000;
const MAP_WIDTH = 340;

/** Same picture as the top bar menu on GNOME: apps/gnome-extension/panel.js. */
const COLORS: Record<number, number[]> = {
    0: [0, 0, 0, 0],
    1: [38, 57, 86, 255],
    2: [66, 74, 90, 255],
    3: [150, 159, 174, 255],
    4: [128, 137, 152, 255],
    128: [120, 153, 204, 255],
    255: [255, 204, 133, 255],
};

/** The small window above the icon next to the clock on Windows. */
export function Menu() {
    const canvas = useRef<HTMLCanvasElement>(null);
    const [today, setToday] = useState<Today>();
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string>();

    const refresh = useCallback(async () => {
        try {
            setToday(await getToday(Math.round(MAP_WIDTH * devicePixelRatio)));
        } catch (e) {
            setError(`${t.failed}: ${e}`);
        }
    }, []);

    useEffect(() => {
        let timer = 0;
        let active = true;
        const loop = async () => {
            await refresh();
            if (active) timer = window.setTimeout(loop, REFRESH_MS);
        };
        loop();
        return () => {
            active = false;
            clearTimeout(timer);
        };
    }, [refresh]);

    useEffect(() => {
        const context = canvas.current?.getContext('2d');
        if (!today?.width || !context) return;
        const image = context.createImageData(today.width, today.height);
        today.map.forEach((value, i) => image.data.set(COLORS[value] ?? COLORS[1], i * 4));
        context.putImageData(image, 0, 0);
    }, [today]);

    const run = async (action: () => Promise<void>) => {
        setBusy(true);
        setError(undefined);
        try {
            await action();
            await refresh();
        } catch (e) {
            setError(String(e));
        } finally {
            setBusy(false);
        }
    };

    if (!today) return error ? <p role="alert" className="menu notice">{error}</p> : null;
    const {tracking, observed} = today;
    return (
        <div className="menu">
            <h1>
                {observed ? t.exploredToday(formatShare(observed, today.total)) : tracking ? t.untouchedToday : t.off}
            </h1>
            {today.width > 0 && <canvas ref={canvas} width={today.width} height={today.height} aria-hidden="true" />}
            <p>
                {observed
                    ? t.facts(formatDuration(today.active_ms), formatLarge(today.distance_px))
                    : !tracking && t.offHint}
            </p>
            {error && <p role="alert" className="notice">{error}</p>}
            <button disabled={busy} onClick={() => run(tracking ? stopTracking : startTracking)}>
                {busy ? (tracking ? t.stopping : t.starting) : tracking ? t.stop : t.start}
            </button>
            <button disabled={busy} onClick={() => run(openMap)}>{t.openMap}</button>
        </div>
    );
}
