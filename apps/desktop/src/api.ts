import {Channel, invoke} from '@tauri-apps/api/core';

export interface Monitor {
    /** Edges of the screen as shares of the desk's width; y runs down and is 0 at the desk. */
    place: {
        left: number;
        top: number;
        right: number;
        bottom: number;
        /** A monitor on its stand, or a laptop on the desk or on a riser. */
        base: 'stand' | 'desk' | 'riser';
    };
    width_px: number;
    height_px: number;
    observed: number;
    active_ms: number;
    distance_px: number;
}

export interface Snapshot {
    tracking: boolean;
    problem: 'extension-missing' | 'extension-disabled' | 'no-gnome-shell' | null;
    revision: number;
    today: string | null;
    days: string[];
    replay: boolean;
    monitors: Monitor[];
}

/** Today's numbers and a small picture of the displays, whose bytes `Menu` colours. */
export interface Today {
    tracking: boolean;
    observed: number;
    total: number;
    active_ms: number;
    distance_px: number;
    width: number;
    height: number;
    map: number[];
}

export type Metric = 'dwell' | 'distance';

/** Positions in recorded order; `time` is in milliseconds after `base`. */
export interface Trail {
    base: number;
    length: number;
    time: Uint32Array;
    monitor: Uint16Array;
    start: Uint16Array;
    x: Uint16Array;
    y: Uint16Array;
}

const RECORD = 12;

function readTrail(buffer: ArrayBuffer, offset: number, base: number): Trail {
    const length = Math.floor((buffer.byteLength - offset) / RECORD);
    const view = new DataView(buffer, offset);
    const shorts = (at: number) => Uint16Array.from({length}, (_, i) => view.getUint16(i * RECORD + at, true));
    return {
        base,
        length,
        time: Uint32Array.from({length}, (_, i) => view.getUint32(i * RECORD, true)),
        monitor: shorts(4),
        start: shorts(6),
        x: shorts(8),
        y: shorts(10),
    };
}

/** `period` is a day, or null for all days. Maps requested afterwards belong to it. */
export const getSnapshot = (period: string | null) => invoke<Snapshot>('snapshot', {period});
export const getToday = (width: number) => invoke<Today>('today', {width});
export const openMap = () => invoke<void>('open_map');
export const startTracking = () => invoke<void>('start_tracking');
export const stopTracking = () => invoke<void>('stop_tracking');
export const setReplay = (enabled: boolean) => invoke<void>('set_replay', {enabled});
export const deleteHistory = (what: string) => invoke<void>('delete_history', {what});

const bytes = async (command: string, args: Record<string, unknown>) =>
    new Uint8Array(await invoke<ArrayBuffer>(command, args));

/** Every mipmap level from full size to 1x1: 0 untouched, 128 estimated, 255 observed. */
export const getTracks = (monitor: number) => bytes('tracks', {monitor});
/** One byte per 8x8 pixel cell, all monitors after each other. */
export const getHeat = (metric: Metric) => bytes('heat', {metric});

export async function getTrail(day: string) {
    const buffer = await invoke<ArrayBuffer>('trail', {day});
    return readTrail(buffer, 8, new DataView(buffer).getFloat64(0, true));
}

export function watchLive(onPoints: (points: Trail) => void) {
    const channel = new Channel<ArrayBuffer>(buffer => onPoints(readTrail(buffer, 0, 0)));
    invoke('watch_live', {channel}).catch(console.error);
}
