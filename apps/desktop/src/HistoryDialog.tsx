import {useEffect, useRef, useState} from 'react';
import {deleteHistory, setReplay, type Snapshot} from './api';
import {formatDay, t} from './text';

interface Props {
    snapshot: Snapshot;
    /** Day that is currently shown, or null for all days. */
    period: string | null;
    onChange: () => Promise<void>;
    onClose: () => void;
}

export function HistoryDialog({snapshot, period, onChange, onClose}: Props) {
    const dialog = useRef<HTMLDialogElement>(null);
    const [asking, setAsking] = useState<string>();
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string>();
    const day = period ?? snapshot.days[0];

    useEffect(() => dialog.current?.showModal(), []);

    const run = async (action: () => Promise<void>) => {
        setBusy(true);
        setError(undefined);
        try {
            await action();
            await onChange();
        } catch (e) {
            setError(String(e));
        } finally {
            setAsking(undefined);
            setBusy(false);
        }
    };

    const removable = (what: string, name: string, effect: string) => (
        <li>
            <div>
                <strong>{name}</strong>
                <p>{effect}</p>
            </div>
            {asking === what ? (
                <div className="confirm">
                    <button className="danger" autoFocus disabled={busy} onClick={() => run(() => deleteHistory(what))}>
                        {busy ? t.deleting : t.deleteForever}
                    </button>
                    <button className="plain" disabled={busy} onClick={() => setAsking(undefined)}>{t.keep}</button>
                </div>
            ) : (
                <button className="plain" disabled={busy} onClick={() => setAsking(what)}>{t.delete}</button>
            )}
        </li>
    );

    return (
        <dialog ref={dialog} onClose={onClose} aria-labelledby="history-title">
            <h2 id="history-title">{t.history}</h2>
            <label className="switch">
                <input
                    type="checkbox"
                    role="switch"
                    checked={snapshot.replay}
                    disabled={busy || !snapshot.monitors.length}
                    onChange={e => run(() => setReplay(e.target.checked))}
                />
                <span>
                    <strong>{t.recordReplay}</strong>
                    <small>{t.recordReplayEffect}</small>
                </span>
            </label>
            {snapshot.days.length > 0 && (
                <ul>
                    {removable(day, formatDay(day), t.deleteDayEffect)}
                    {removable('replay', t.replayData, t.deleteReplayEffect)}
                    {removable('everything', t.everything, t.deleteAllEffect)}
                </ul>
            )}
            {error && <p role="alert" className="notice">{error}</p>}
            <button className="primary on" onClick={() => dialog.current?.close()}>{t.done}</button>
        </dialog>
    );
}
