import {useCallback, useEffect, useRef, useState} from 'react';
import {
    getHeat, getSnapshot, getTracks, getTrail, startTracking, stopTracking, watchLive,
    type Metric, type Monitor, type Snapshot, type Trail,
} from './api';
import {HistoryDialog} from './HistoryDialog';
import {Map} from './Map';
import {Replay} from './Replay';
import type {Scene} from './scene/scene';
import {formatCount, formatDay, formatDuration, formatLarge, formatShare, t} from './text';

const REFRESH_MS = 1000;
/** Live steps are drawn as they arrive; the stored map only corrects them now and then. */
const RELOAD_MS = 20_000;

type Layer = 'tracks' | Metric;

export function App() {
    const scene = useRef<Scene>(null);
    const [ready, setReady] = useState(false);
    const [layer, setLayer] = useState<Layer>('tracks');
    const [period, setPeriod] = useState<string | null>(null);
    const [snapshot, setSnapshot] = useState<Snapshot>();
    const [selected, setSelected] = useState<number>();
    const [replay, setReplay] = useState<Trail>();
    const [managing, setManaging] = useState(false);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string>();
    const [notice, setNotice] = useState<string>();

    const refresh = useCallback(async () => {
        try {
            setSnapshot(await getSnapshot(period));
            setError(undefined);
        } catch (e) {
            setError(`${t.failed}: ${e}`);
        }
    }, [period]);

    useEffect(() => {
        let timer = 0;
        let active = true;
        // Waits for each answer, so a slow disk never piles up requests.
        const loop = async () => {
            if (!document.hidden) await refresh();
            if (active) timer = window.setTimeout(loop, REFRESH_MS);
        };
        loop();
        return () => {
            active = false;
            clearTimeout(timer);
        };
    }, [refresh]);

    const monitors = snapshot?.monitors ?? [];
    const arrangement = JSON.stringify(monitors.map(m => [m.place, m.width_px, m.height_px]));
    useEffect(() => {
        if (!ready || !monitors.length) return;
        scene.current?.setMonitors(monitors);
        setSelected(undefined);
    }, [ready, arrangement]);

    // Stored tracks: at once for another view, rarely for mere progress.
    const revision = snapshot?.revision;
    const loaded = useRef({view: '', at: 0});
    useEffect(() => {
        if (!ready || !monitors.length || replay) return;
        const view = `${arrangement} ${period}`;
        if (loaded.current.view === view && performance.now() - loaded.current.at < RELOAD_MS) return;
        loaded.current = {view, at: performance.now()};
        monitors.forEach((_, i) => getTracks(i).then(map => {
            if (loaded.current.view === view) scene.current?.setTracks(i, map);
        }, console.error));
    }, [ready, arrangement, period, revision, replay]);

    useEffect(() => {
        if (!ready || !monitors.length) return;
        if (layer === 'tracks' || replay) {
            scene.current?.showHeat(false);
            return;
        }
        let current = true;
        getHeat(layer).then(cells => {
            if (!current) return;
            scene.current?.setHeat(cells);
            scene.current?.showHeat(true);
        }, console.error);
        return () => {
            current = false;
        };
    }, [ready, arrangement, period, revision, layer, replay]);

    const showsToday = !replay && (period === null || period === snapshot?.today);
    const live = useRef(showsToday);
    live.current = showsToday;
    useEffect(() => watchLive(points => {
        if (live.current) scene.current?.walk(points, 0, points.length, true);
    }), []);

    const select = (monitor: number | undefined) => {
        setSelected(monitor);
        scene.current?.camera.show(monitor);
        scene.current?.invalidate();
    };

    const toggle = async () => {
        const was = snapshot?.tracking;
        setBusy(true);
        setNotice(undefined);
        try {
            await (was ? stopTracking() : startTracking());
            // Stopping saves first; wait until the recorder is really gone.
            for (let i = 0; i < 20; i++) {
                const next = await getSnapshot(period);
                setSnapshot(next);
                if (next.tracking !== was) break;
                await new Promise(resolve => setTimeout(resolve, 100));
            }
        } catch (e) {
            setNotice(String(e));
        } finally {
            setBusy(false);
        }
    };

    const startReplay = async () => {
        const day = period ?? snapshot?.today;
        if (!day) return;
        setNotice(undefined);
        try {
            const trail = await getTrail(day);
            if (trail.length > 1) setReplay(trail);
            else setNotice(snapshot?.replay ? t.replayEmpty : t.replayOff);
        } catch (e) {
            setNotice(`${t.failed}: ${e}`);
        }
    };
    const closeReplay = () => {
        loaded.current.view = '';
        setReplay(undefined);
    };

    const tracking = snapshot?.tracking ?? false;
    const problem = snapshot?.problem ?? null;
    const shown = selected === undefined ? monitors : monitors.slice(selected, selected + 1);
    const observed = sum(shown, m => m.observed);
    const message = notice ?? error ?? (problem && t.problems[problem]);

    const headline = () => {
        if (!observed) return period === null ? t.untouched : t.untouchedDay;
        if (layer === 'dwell') return t.rested(formatDuration(sum(shown, m => m.active_ms)));
        if (layer === 'distance') return t.travelled(formatLarge(sum(shown, m => m.distance_px)));
        const share = formatShare(observed, sum(shown, m => m.width_px * m.height_px));
        return selected === undefined ? t.explored(share) : t.exploredMonitor(share);
    };

    return (
        <main>
            <Map scene={scene} onReady={() => setReady(true)} onFail={setNotice} onSelect={select} />

            <header>
                {!replay && (
                    <Choice
                        name={t.layer}
                        value={layer}
                        options={[['tracks', t.tracks], ['dwell', t.dwell], ['distance', t.distance]]}
                        onChange={setLayer}
                    />
                )}
                {monitors.length > 1 && (
                    <Choice
                        name={t.view}
                        value={selected}
                        options={[[undefined, t.allMonitors], ...monitors.map((_, i) => [i, `${i + 1}`, t.monitor(i + 1)] as const)]}
                        onChange={select}
                    />
                )}
                {!replay && snapshot && monitors.length > 0 && (
                    <div className="tools">
                        {snapshot.days.length > 0 && <><select
                            aria-label={t.period}
                            value={period ?? ''}
                            onChange={e => {
                                setNotice(undefined);
                                setPeriod(e.target.value || null);
                            }}
                        >
                            <option value="">{t.allDays}</option>
                            {snapshot.days.map(d => (
                                <option key={d} value={d}>{d === snapshot.today ? t.today : formatDay(d)}</option>
                            ))}
                        </select>
                        <button className="plain" onClick={startReplay}>{t.replayDay}</button></>}
                        <button className="plain" onClick={() => setManaging(true)}>{t.history}</button>
                    </div>
                )}
            </header>

            <footer>
                {replay ? <Replay trail={replay} scene={scene} onClose={closeReplay} /> : snapshot && (
                    <>
                        <div className="summary">
                            <h1>{headline()}</h1>
                            {!observed ? !tracking && <p>{t.intro}</p> : layer === 'tracks' ? (
                                <p className="legend">
                                    <span className="key walked">{t.seen(formatCount(observed))}</span>
                                    <span className="key guessed">{t.estimated}</span>
                                </p>
                            ) : (
                                <p className="legend">{t.little}<span className="ramp" />{t.much}</p>
                            )}
                            {message && <p role="alert" className="notice">{message}</p>}
                        </div>
                        <div className="record">
                            {tracking && <p>{t.keepsRunning}</p>}
                            <button
                                className={tracking ? 'primary on' : 'primary'}
                                disabled={busy || (!tracking && problem !== null)}
                                onClick={toggle}
                            >
                                {busy ? (tracking ? t.stopping : t.starting) : tracking ? t.stop : t.start}
                            </button>
                        </div>
                    </>
                )}
                {!snapshot && message && <p role="alert" className="notice">{message}</p>}
            </footer>

            {managing && snapshot && (
                <HistoryDialog
                    snapshot={snapshot}
                    period={period}
                    onChange={async () => {
                        loaded.current.view = '';
                        const next = await getSnapshot(period);
                        if (!next.monitors.length) scene.current?.clear();
                        if (period && !next.days.includes(period)) setPeriod(null);
                        setSnapshot(next);
                    }}
                    onClose={() => setManaging(false)}
                />
            )}
        </main>
    );
}

interface ChoiceProps<T> {
    name: string;
    value: T;
    /** Value, visible text and, if that is too short, a spoken one. */
    options: (readonly [T, string, string?])[];
    onChange: (value: T) => void;
}

function Choice<T>({name, value, options, onChange}: ChoiceProps<T>) {
    return (
        <fieldset>
            <legend>{name}</legend>
            {options.map(([option, text, spoken]) => (
                <label key={text}>
                    <input type="radio" name={name} aria-label={spoken} checked={option === value} onChange={() => onChange(option)} />
                    {text}
                </label>
            ))}
        </fieldset>
    );
}

const sum = (monitors: Monitor[], value: (m: Monitor) => number) =>
    monitors.reduce((total, m) => total + value(m), 0);
