import {useEffect, useRef, type KeyboardEvent, type PointerEvent, type RefObject} from 'react';
import {Scene} from './scene/scene';
import {t} from './text';

interface Props {
    scene: RefObject<Scene | null>;
    onReady: () => void;
    onFail: (error: string) => void;
    onSelect: (monitor: number | undefined) => void;
}

const FPS = import.meta.env.VITE_SHOW_FPS;

/** The desk with the monitors, filling the window behind everything else. */
export function Map({scene, onReady, onFail, onSelect}: Props) {
    const canvas = useRef<HTMLCanvasElement>(null);
    const overlay = useRef<HTMLCanvasElement>(null);
    const meter = useRef<HTMLOutputElement>(null);
    const drag = useRef<{at: [number, number]; travelled: number}>(null);

    useEffect(() => {
        const target = overlay.current!;
        let current: Scene;
        try {
            current = new Scene(canvas.current!, target);
        } catch (e) {
            onFail(`${t.noGraphics} (${e})`);
            return;
        }
        scene.current = current;
        // The map keeps clear of the texts above and below it.
        const resize = () => {
            const height = (selector: string) => document.querySelector(selector)?.getBoundingClientRect().height ?? 0;
            current.resize({top: height('header') + 18, right: 48, bottom: height('footer') + 26, left: 48});
        };
        const observer = new ResizeObserver(resize);
        observer.observe(target);
        for (const e of document.querySelectorAll('header, footer')) observer.observe(e);
        // React registers wheel listeners as passive, which cannot stop page zoom.
        const onWheel = (e: WheelEvent) => {
            e.preventDefault();
            const pixels = e.deltaMode === WheelEvent.DOM_DELTA_LINE ? e.deltaY * 40 : e.deltaY;
            current.camera.zoom(2 ** (pixels / 260), position(e, target));
            current.invalidate();
        };
        target.addEventListener('wheel', onWheel, {passive: false});
        if (FPS) countFrames(current, meter.current!);
        onReady();
        return () => {
            observer.disconnect();
            target.removeEventListener('wheel', onWheel);
            current.dispose();
            scene.current = null;
        };
    }, []);

    const onPointerDown = (e: PointerEvent) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        drag.current = {at: position(e, overlay.current!), travelled: 0};
    };
    const onPointerMove = (e: PointerEvent) => {
        if (!drag.current || !scene.current) return;
        const at = position(e, overlay.current!);
        drag.current.travelled += Math.abs(e.movementX) + Math.abs(e.movementY);
        if (drag.current.travelled > 4) {
            scene.current.camera.drag(drag.current.at, at);
            scene.current.invalidate();
        }
        drag.current.at = at;
    };
    const onPointerUp = () => {
        const clicked = drag.current && drag.current.travelled <= 4;
        if (clicked) onSelect(scene.current?.monitorAt(drag.current!.at));
        drag.current = null;
    };
    const onKeyDown = (e: KeyboardEvent) => {
        const camera = scene.current?.camera;
        if (!camera) return;
        const actions: Record<string, () => void> = {
            Escape: () => onSelect(undefined),
            '+': () => camera.zoom(0.7, camera.shift),
            '=': () => camera.zoom(0.7, camera.shift),
            '-': () => camera.zoom(1 / 0.7, camera.shift),
            ArrowLeft: () => camera.step(-0.15, 0),
            ArrowRight: () => camera.step(0.15, 0),
            ArrowUp: () => camera.step(0, -0.15),
            ArrowDown: () => camera.step(0, 0.15),
        };
        const action = actions[e.key];
        if (action) {
            e.preventDefault();
            action();
            scene.current!.invalidate();
        }
    };

    return (
        <div className="map">
            <canvas ref={canvas} />
            <canvas
                ref={overlay}
                tabIndex={0}
                role="application"
                aria-label={t.map}
                onPointerDown={onPointerDown}
                onPointerMove={onPointerMove}
                onPointerUp={onPointerUp}
                onPointerCancel={() => (drag.current = null)}
                onKeyDown={onKeyDown}
            />
            {FPS && <output ref={meter} className="meter" />}
        </div>
    );
}

/** Window position from -1 to 1, upwards positive. */
function position(e: {clientX: number; clientY: number}, element: Element): [number, number] {
    const box = element.getBoundingClientRect();
    return [((e.clientX - box.x) / box.width) * 2 - 1, 1 - ((e.clientY - box.y) / box.height) * 2];
}

/** Development aid: frames per second while the scene is moving. */
function countFrames(scene: Scene, output: HTMLOutputElement) {
    let times: number[] = [];
    scene.onFrame = () => {
        const now = performance.now();
        if (now - (times.at(-1) ?? now) > 100) times = [];
        times.push(now);
        times = times.slice(-120);
        if (times.length > 10) {
            const slowest = Math.max(...times.slice(1).map((v, i) => v - times[i]));
            const rate = (1000 * (times.length - 1)) / (now - times[0]);
            output.value = `${rate.toFixed(0)} fps, slowest ${slowest.toFixed(0)} ms`;
        }
    };
}
