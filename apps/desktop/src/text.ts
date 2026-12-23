export const language = navigator.language.startsWith('tr') ? 'tr' : 'en';

const en = {
    explored: (share: string) => `You have explored ${share} of your desktop`,
    exploredMonitor: (share: string) => `You have explored ${share} of this monitor`,
    rested: (time: string) => `Your cursor was out for ${time}`,
    travelled: (distance: string) => `Your cursor travelled ${distance} pixels`,
    untouched: 'Untouched snow',
    untouchedDay: 'No tracks on this day',
    seen: (n: string) => `${n} pixels visited`,
    estimated: 'Estimated path',
    little: 'Little',
    much: 'Much',
    intro: 'Start tracking and move your mouse. Only cursor positions are recorded, encrypted, on this computer.',
    layer: 'Map',
    tracks: 'Tracks',
    dwell: 'Time',
    distance: 'Movement',
    view: 'Monitor',
    allMonitors: 'All',
    monitor: (n: number) => `Monitor ${n}`,
    period: 'Period',
    allDays: 'All days',
    today: 'Today',
    start: 'Start tracking',
    stop: 'Stop tracking',
    starting: 'Starting…',
    stopping: 'Stopping…',
    keepsRunning: 'Continues when you close this window',
    map: 'Map of your desktop. Scroll or press + and - to zoom, drag or use the arrow keys to move, Escape to see everything.',
    noGraphics: 'The map needs WebGL2, which this system does not offer',
    failed: 'Could not read the history',
    replay: 'Replay',
    replayDay: 'Replay the day',
    replayOff: 'Replay needs movement recording. Turn it on under History.',
    replayEmpty: 'No movement was recorded for replay on this day.',
    play: 'Play',
    pause: 'Pause',
    speed: 'Speed',
    position: 'Time of day',
    skipRests: 'Skip rests',
    closeReplay: 'Back to the map',
    history: 'History',
    recordReplay: 'Record movement for replay',
    recordReplayEffect: 'Keeps the exact path and time of your cursor for 30 days.',
    delete: 'Delete',
    deleteForever: 'Delete forever',
    deleting: 'Deleting…',
    keep: 'Keep',
    deleteDayEffect: 'Removes the tracks, times and replay of this day.',
    replayData: 'Replay recordings',
    deleteReplayEffect: 'Your maps stay.',
    everything: 'All history',
    deleteAllEffect: 'Leaves untouched snow.',
    done: 'Done',
    hours: (h: number, m: number) => (h ? `${h} h ${m} min` : m ? `${m} min` : 'less than a minute'),
    problems: {
        'extension-missing': 'GNOME needs the PixelTrail extension to see the cursor. Run scripts/install-gnome-extension.sh, then log out and back in.',
        'extension-disabled': 'The PixelTrail extension is installed but off. Turn it on in the Extensions app.',
        'no-gnome-shell': 'On Linux, PixelTrail works only in a GNOME session.',
    },
};

const tr: typeof en = {
    explored: share => `Masaüstünün ${share} kadarını gezdin`,
    exploredMonitor: share => `Bu monitörün ${share} kadarını gezdin`,
    rested: time => `İmlecin ${time} yoldaydı`,
    travelled: distance => `İmlecin ${distance} piksel yol aldı`,
    untouched: 'El değmemiş kar',
    untouchedDay: 'Bu gün hiç iz yok',
    seen: n => `${n} piksele uğradın`,
    estimated: 'Tahmini yol',
    little: 'Az',
    much: 'Çok',
    intro: 'Takibi başlat ve fareni gezdir. Yalnızca imleç konumu kaydedilir; şifreli olarak, bu bilgisayarda.',
    layer: 'Harita',
    tracks: 'İzler',
    dwell: 'Süre',
    distance: 'Hareket',
    view: 'Monitör',
    allMonitors: 'Tümü',
    monitor: n => `Monitör ${n}`,
    period: 'Dönem',
    allDays: 'Tüm günler',
    today: 'Bugün',
    start: 'Takibi başlat',
    stop: 'Takibi durdur',
    starting: 'Başlatılıyor…',
    stopping: 'Durduruluyor…',
    keepsRunning: 'Pencereyi kapatsan da sürer',
    map: 'Masaüstünün haritası. Yakınlaşmak için kaydır ya da + ve - tuşlarını, gezinmek için sürükle ya da ok tuşlarını kullan. Escape tümünü gösterir.',
    noGraphics: 'Harita için WebGL2 gerekiyor, bu sistemde yok',
    failed: 'Geçmiş okunamadı',
    replay: 'Tekrar',
    replayDay: 'Günü oynat',
    replayOff: 'Oynatmak için hareket kaydı gerekiyor. Geçmiş bölümünden aç.',
    replayEmpty: 'Bu gün için hareket kaydı yok.',
    play: 'Oynat',
    pause: 'Duraklat',
    speed: 'Hız',
    position: 'Günün saati',
    skipRests: 'Beklemeleri atla',
    closeReplay: 'Haritaya dön',
    history: 'Geçmiş',
    recordReplay: 'Oynatmak için hareketi kaydet',
    recordReplayEffect: 'İmlecin tam yolunu ve zamanını 30 gün saklar.',
    delete: 'Sil',
    deleteForever: 'Kalıcı olarak sil',
    deleting: 'Siliniyor…',
    keep: 'Vazgeç',
    deleteDayEffect: 'Bu günün izlerini, sürelerini ve hareket kaydını siler.',
    replayData: 'Hareket kayıtları',
    deleteReplayEffect: 'Haritaların kalır.',
    everything: 'Tüm geçmiş',
    deleteAllEffect: 'Geriye el değmemiş kar kalır.',
    done: 'Tamam',
    hours: (h, m) => (h ? `${h} sa ${m} dk` : m ? `${m} dk` : 'bir dakikadan az'),
    problems: {
        'extension-missing': "GNOME'da imleci görmek için PixelTrail eklentisi gerekiyor. scripts/install-gnome-extension.sh betiğini çalıştır, sonra oturumu kapatıp aç.",
        'extension-disabled': 'PixelTrail eklentisi kurulu ama kapalı. Uzantılar uygulamasından aç.',
        'no-gnome-shell': "PixelTrail Linux'ta yalnızca GNOME oturumunda çalışır.",
    },
};

export const t = language === 'tr' ? tr : en;

const integer = new Intl.NumberFormat(language);
const rounded = new Intl.NumberFormat(language, {notation: 'compact', compactDisplay: 'long', maximumSignificantDigits: 3});
const percentage = new Intl.NumberFormat(language, {style: 'percent', maximumSignificantDigits: 2});
const time = new Intl.DateTimeFormat(language, {timeStyle: 'medium'});
const day = new Intl.DateTimeFormat(language, {day: 'numeric', month: 'long', weekday: 'long', timeZone: 'UTC'});

export const formatCount = (n: number) => integer.format(n);
export const formatLarge = (n: number) => rounded.format(n);
export const formatShare = (part: number, whole: number) => percentage.format(whole ? part / whole : 0);
export const formatTime = (ms: number) => time.format(ms);
/** Days arrive as YYYY-MM-DD, which JavaScript reads as UTC. */
export const formatDay = (date: string) => day.format(new Date(date));
export const formatDuration = (ms: number) => {
    const minutes = Math.round(ms / 60_000);
    return t.hours(Math.floor(minutes / 60), minutes % 60);
};
