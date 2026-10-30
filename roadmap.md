# PixelTrail — Sıfırdan tamamlanmaya geliştirme yol haritası

Hazırlanma: 30 Ekim 2026. Ana gereksinim kaynağı: `Özet.txt`.

Bu belge geliştiriciye veya kodlama ajanına uygulanabilir iş sırası verir. İlk çalışan prototip Windows içindir. Önce Windows 1.0 tamamlanır; macOS ve Linux çalışmaları ayrı teslim kapılarından geçer. Bir yol haritası başarıyı garanti etmez: burada “%100”, kapsamı tanımlanmış bütün gereksinimlerin uygulanması, ölçülmesi ve teslim kanıtlarının bulunmasıdır. Kutuları yalnızca ilgili kabul koşulu sağlandığında işaretle.

## 1. Ürün kapsamı ve değişmez kurallar

PixelTrail, kullanıcının izniyle imleç konumlarını yerel olarak işler; keşfedilen ekran alanını, hareket geçmişini, süre ve mesafe haritalarını gösterir.

### 1.1 Teslim seviyeleri

| Teslim | Zorunlu kapsam | Tamamlanma tanımı |
|---|---|---|
| P0 — Windows prototipi | Konum yakalama, ekran modeli, gözlemlenen keşif, boşluk yönetimi, açık başlat/durdur, yerel kayıt ve basit görüntüleme | Gerçek Windows cihazında uçtan uca çalışan dikey kesit; aşama 00–05 kapıları geçilmiş |
| W1 — Windows 1.0 | Şifreli kalıcı kayıt, iki kapsama katmanı, heatmap, replay, silme/saklama, tepsi, ayarlar, dışa/içe aktarma, başarımlar, erişilebilir arayüz, kurulum ve imzalı güncelleme | Aşama 00–13 ve Windows final kontrolü tamamlanmış |
| X1 — Çoklu platform | macOS, X11, belgelenmiş Wayland yetenekleri; platforma özel paketler | W1 + aşama 14 ve platform test matrisleri tamamlanmış |

İlk destek hedefi Windows 11 x64'tür. Windows ARM64, eski Windows sürümleri ve sanal masaüstü ortamları test edilmeden destek listesine eklenmez. İlk ürün çevrimdışı çalışır; hesap, sunucu, abonelik ve bulut eşitleme kapsam dışıdır. Güncelleme kontrolü ayrı ve kullanıcı tercihlidir.

### 1.2 Veri ve davranış sözleşmesi

- [ ] Ana keşif oranını yalnızca OS'den gözlemlenen hotspot konumlarından hesapla.
- [ ] Ardışık örnekler arasındaki supercover çizgisini ayrı “tahmini kapsama” katmanında tut.
- [ ] OS'nin hiç teslim etmediği hareketleri kayıpsız yakaladığını iddia etme. Kayıpsızlık yalnızca motora ulaşan ve kayda kabul edilen örnekler içindir.
- [ ] Sürükleme sırasında da yalnızca koordinat/zaman işle; tuş, tıklama içeriği, pencere adı, ekran görüntüsü, URL ve pano toplama.
- [ ] İlk açılışta takip kapalı olsun. Kullanıcı başlatmadan hook kurma; tepside durumu görünür göster.
- [ ] Replay varsayılan kapalı, etkinleştirilirse varsayılan saklama 30 gün olsun. Replay kapalıyken özetlerin kalıcılaştırılması için gereken geçici hareket bloklarını işlem tamamlanınca sil.
- [ ] Otomatik başlatma ve güncelleme kontrolü varsayılan kapalı olsun. Telemetri gönderme.
- [ ] Arayüzü kapatınca UI süreci ve ona ait WebView2 alt süreçleri sonlansın; motor açıkça seçilen takip durumuyla devam etsin.
- [ ] “Takibi duraklat”, “Arayüzü kapat” ve “PixelTrail'den tamamen çık” ayrı eylemler olsun.
- [ ] Oturum kilidi, uyku, erişilemeyen masaüstü ve depolama hatasını normal çalışma durumları olarak ele al.

## 2. Teknoloji yığını ve seçim gerekçeleri

Sürüm politikası: Kurulum gününde birbirleriyle çalışan kararlı sürümleri seç; Rust sürümünü `rust-toolchain.toml`, Node sürümünü `.node-version`, npm sürümünü `packageManager`, bağımlılık çözümünü `Cargo.lock` ve `package-lock.json` ile sabitle. Belgede doğrulanmamış yama sürümü uydurma. Her yükseltmeyi aynı kabul testlerinden geçir.

| Katman | Seçim | Kullanım |
|---|---|---|
| Motor | Rust stable, edition 2024, MSVC x64 | UI'den bağımsız işlem, güvenli veri modeli |
| Windows bağlayıcı | `windows` crate, Win32 API | Hook, mesaj döngüsü, ekranlar, DPAPI, named pipe, oturum olayları |
| Kuyruk | Önceden ayrılmış bounded SPSC ring; ör. `rtrb` | Callback → işlemci; seçilen uygulamada allocation/kilit olmadığını ölç |
| Keşif | `Vec<u64>` bitset, 256×256 tile | Tam çözünürlükte gözlemlenen/tahmini katman |
| Codec | Özel sürümlü blok, ZigZag/varint, `zstd` | Zaman ve koordinat deltaları, bağımsız blok açma |
| Veritabanı | SQLCipher + `rusqlite` | Şifreli SQLite, WAL, tek yazıcı |
| Anahtar | OS RNG, Windows DPAPI, `zeroize` | Rastgele veri anahtarı, kullanıcı kapsamında koruma |
| Protokol | `serde`, sürümlü JSON kontrol mesajları + sınırlı binary veri çerçeveleri | Motor/UI iletişimi |
| UI kabuğu | Tauri 2 | Paketlenmiş yerel arayüz, sınırlı Rust komutları |
| UI | React + TypeScript strict + Vite | Ekranlar, formlar ve durum yönetimi |
| Görselleştirme | WebGL2; Canvas2D sınırlı fallback | Tile haritası, heatmap, replay |
| Stil | CSS modules + CSS değişkenleri | Tema, erişilebilir kontrast, responsive düzen |
| UI state | React state/reducer; gerekirse küçük Zustand store | Anlık kontrol durumu; büyük hareket dizilerini React state'e koyma |
| Tepsi | Motorun Win32 mesaj döngüsünde `Shell_NotifyIconW` | UI kapalıyken kontrol ve durum |
| Log | `tracing`, boyutu sınırlı dönen yerel log | Hata ve performans teşhisi; koordinat/anahtar içermez |
| Rust doğrulama | `cargo test`, `proptest`, `criterion`, uygun ortamda `cargo-fuzz` | Algoritma, codec, yük, kötü girdi |
| UI doğrulama | Vitest, React Testing Library, Playwright | Bileşen ve tarayıcı testleri; gerçek Tauri smoke ayrı |
| CI | GitHub Actions veya eşdeğer Windows runner | Derleme, test, paket ve sürüm kanıtı |
| Dağıtım | Tauri NSIS kullanıcı kurulumu, Authenticode, Tauri updater | İki executable, imzalı kurulum/güncelleme |

Windows Tauri geliştirmesi C++ Build Tools, Windows SDK ve WebView2 gerektirir. MSVC Rust hedefini seç. [Tauri ön koşulları](https://v2.tauri.app/start/prerequisites/)

SQLCipher entegrasyonu ilk teknik risktir. `rusqlite` SQLCipher seçeneklerini sunar; kullanılacak feature kombinasyonunun Windows MSVC'de gerçekten derlendiğini spike ile doğrula. Topluluk kaynak derlemesi ile Zetetic'in lisanslı Windows paketi ayrı seçeneklerdir. Satın alma kararı olmadan ticari paketi zorunlu kabul etme. [rusqlite](https://github.com/rusqlite/rusqlite), [SQLCipher Windows](https://www.zetetic.net/sqlcipher/sqlcipher-windows/)

## 3. Hedef mimari ve depo yapısı

```text
Windows hook / oturum / ekran olayları
          ↓ bounded kuyruk + kayıp sayacı
Rust işlemci: zaman → koordinat → keşif / heatmap / blok
          ↓ bounded depolama kuyruğu
Tek DB yazıcısı → SQLCipher
          ↑ sınırlı sorgu işçisi / kısa read transaction
Named pipe → Tauri Rust köprüsü → React / WebGL2
```

İş parçacıkları: native mesaj döngüsü, veri işlemci, depolama işçisi; ihtiyaç oldukça sınırlı IPC/sorgu işçisi. Her fare olayına görev açma. Disk ve UI yavaşladığında callback beklemesin. Sorgular ile yazmayı kısa, sınırlı işler üzerinden koordine et; bütün geçmişi RAM'e alma.

```text
PixelTrail/
  Özet.txt
  roadmap.md
  Cargo.toml
  Cargo.lock
  rust-toolchain.toml
  crates/
    core/             # OS bağımsız tipler, keşif, heatmap, durum makinesi
    platform/         # CaptureBackend, DisplayProvider, SessionObserver
    platform-windows/ # Win32 ve küçük unsafe sınırları
    codec/            # blok formatı, doğrulama, sıkıştırma
    storage/          # SQLCipher, migration, retention, recovery
    protocol/         # istek/cevap türleri ve sürüm anlaşması
    engine/           # pixeltrail-engine.exe; süreç bileşimi ve tepsi
    cli/              # teşhis, sentetik benchmark, veri doğrulama
  apps/desktop/
    src/              # React arayüzü
    src-tauri/        # pixeltrail.exe; Rust IPC köprüsü
    package.json
    package-lock.json
  tests/fixtures/     # sentetik, kişisel veri içermeyen golden dosyalar
  scripts/           # setup-check.ps1, check.ps1, package.ps1
  docs/
    decisions/       # mimari karar kayıtları
    specs/           # koordinat, IPC, blok, saklama sözleşmeleri
    verification/    # test ve benchmark sonuçları
    user/            # kurulum, gizlilik, kullanım, sorun giderme
  .github/workflows/
```

Bağımlılık yönü: `core` Tauri/Win32/SQLCipher bilmez. `platform-windows` platform arayüzlerini uygular. `engine` modülleri birleştirir. UI yalnızca `protocol` üzerinden erişir. Veritabanını doğrudan frontend'e açma.

Veri dizini `%LOCALAPPDATA%\PixelTrail\` olsun; DB, korunan anahtar, log ve geçici işler için ayrı alt dizinler kullan. Repo ve bulut eşitleme klasörlerine canlı veritabanı yazma. Dosya izinlerini geçerli kullanıcıyla sınırla.

## 4. Her görev için uygulama talimatı

1. Bağlı olduğu aşamanın kabul koşulunu kontrol et.
2. Gereksinim ve değişecek modülleri belirle; karar değişiyorsa kısa ADR yaz.
3. Çalışan en küçük uçtan uca değişikliği uygula.
4. Algoritma, veri bütünlüğü ve hata yollarını ilgili testlerle doğrula; görsel/metinsel basit değişikliklere gereksiz test ekleme.
5. Gerçek Windows davranışı gerektiren konuyu yalnızca mock testle tamamlandı sayma.
6. Sonuçları `docs/verification/<aşama>-<tarih>.md` içine ortam, komut, sonuç ve bilinen eksiklerle kaydet.
7. Kodun yanında kullanım ve format belgelerini güncelle. Ardından roadmap kutusunu işaretle.
8. Başarısız kapıyı atlayıp sonraki aşamayı tamamlandı gösterme. Eksik özellik için kullanıcıya sahte başarı mesajı verme.

Önerilen görev kaydı: `ID | kapsam | bağımlılık | uygulama | test | kanıt yolu | durum`. Takvim tahmini yerine kapıları takip et. Donanım, sertifika veya macOS cihazı bekleniyorsa görevi açık bırak.

## 5. Aşama 00 — Kapsam, sözleşmeler ve çalışma ortamı

**Bağımlılık:** Yok. **Çıktı:** Tek komutla kontrol edilebilen geliştirme ortamı.

- [ ] `docs/specs/product.md`: P0/W1/X1 kapsamlarını, kayıt varsayılanlarını ve hedef Windows sürümlerini yaz.
- [ ] `docs/specs/metrics.md`: gözlemlenen piksel, tahmini kapsama, süre, mesafe, aktif süre, boşluk ve keşif paydasını tanımla.
- [ ] Git deposunu ve `.gitignore` oluştur; DB, anahtarlar, `.env`, kişisel export, build çıktısı ve imza sırlarını hariç tut.
- [ ] Git, Rust/rustup MSVC, C++ masaüstü Build Tools, Windows SDK, Node LTS, npm ve WebView2 kurulumlarını doğrula. Yerel SQLCipher build gerektirirse CMake/Ninja ve seçilen crypto sağlayıcısının gereksinimlerini ekle.
- [ ] `rustc -Vv`, `cargo -V`, `node --version`, `npm --version`, Windows build ve SDK sürümlerini ortam raporuna yaz.
- [ ] Cargo workspace ile Tauri React/TypeScript uygulamasını kur. Tauri Rust paketini workspace'e açıkça ekle; iç içe çakışan workspace bırakma.
- [ ] `cargo fmt --check`, Clippy, test, TypeScript, frontend build için `scripts/check.ps1` oluştur.
- [ ] GitHub kullanılacaksa Windows CI ekle; ağ/hesap gerektiren yayın adımlarını test pipeline'ından ayır.

**Kabul:** Temiz checkout üzerinde motor ve boş UI debug/release derlenir; UI açılıp kapanır; makineye özgü mutlak include/lib yolu kullanılmaz.

## 6. Aşama 01 — Windows fizibilitesi ve şifreleme spike'ı

**Bağımlılık:** 00. **Çıktı:** En riskli varsayımlar için ölçülmüş kararlar.

### 6.1 Yakalama deneyi

- [ ] Ayrı mesaj döngüsünde `SetWindowsHookExW(WH_MOUSE_LL)` kur; yalnızca hareket olayını işlemciye aktar.
- [ ] Callback içinde minimal sabit boyutlu kayıt kopyala. Allocation, dosya, log, sıkıştırma ve bloklayan kilit kullanma.
- [ ] `nCode < 0` ve diğer bütün uygun akışlarda `CallNextHookEx` zincirini koru; girdiyi engelleme.
- [ ] Hook'u RAII ile kaldır; callback'ten Rust panic'in FFI sınırını aşmasını önle.
- [ ] `MSLLHOOKSTRUCT.pt`, olay zamanı ve injected bayraklarını incele. Injected bilgisi kalite metadatasıdır; bütün imleç sıçramalarını saptadığını varsayma.
- [ ] Per-Monitor V2 DPI farkındalığını pencere/hook kurulumundan önce manifest ile tanımla. API konumunu tekrar ölçekleyip çift dönüşüm yapma.
- [ ] Tek ekran, iki ekran, negatif koordinat, farklı DPI, döndürülmüş monitör ve uzak masaüstünde köşe noktalarını test et.
- [ ] Raw Input ile tetiklenen konum sorgusunu karşılaştırmalı deney olarak uygula; ham deltadan ekran konumu üretme. Sonuçlara göre yakalama kararını ADR'ye yaz.

Windows hook callback'i gecikirse kaldırılabilir; hook'u kuran iş parçacığı mesaj döngüsüne ihtiyaç duyar. Hook koordinat alanı per-monitor-aware ekran koordinatıdır. Bu davranışları testlerin temeli yap. [LowLevelMouseProc](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelmouseproc), [MSLLHOOKSTRUCT](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-msllhookstruct)

### 6.2 SQLCipher deneyi

- [ ] Ayrı küçük binary ile şifreli DB oluştur, yaz, kapat ve tekrar aç.
- [ ] SQLCipher etkinliğini `cipher_version` ve çalışma zamanı SQLite sürümüyle doğrula; yanlışlıkla normal SQLite bağlanırsa başlatmayı reddet.
- [ ] Yanlış/eksik anahtarla açmanın başarısız olduğunu ve standart SQLite aracının içeriği okuyamadığını test et.
- [ ] WAL, yeniden açma, online backup ve migration deneyi yap; gerekli crypto DLL'lerinin paketlenmesini doğrula.
- [ ] Lisans ve dağıtılabilir binary kararını belgeleyip temiz Windows runner'da release build üret.

**Kabul:** Ekran koordinatı doğruluğu ve şifreli depolama için gerçek test raporu var. Çözülemeyen SQLCipher problemi açıkken düz metin kalıcı kayıtla devam edip aşamayı kapatma.

## 7. Aşama 02 — Veri modeli, ekran dönemleri ve durum makinesi

**Bağımlılık:** 01. **Çıktı:** UI ve OS'den bağımsız test edilebilir çekirdek.

### 7.1 Tipler

- [ ] `SessionId`, `Sequence`, `MonotonicNs`, `UtcAnchor`, `LayoutEpochId`, `MonitorId`, `CaptureSource`, `QualityFlags` tanımla.
- [ ] `MotionSample`: session, sequence, monoton zaman, layout epoch, signed x/y ve kalite bilgisi içersin.
- [ ] `Gap`: başlangıç/bitiş, neden, biliniyorsa kayıp sayısı; bilinmeyen kaybı sıfır gösterme.
- [ ] Monitör kaydı: uygulama kimliği, OS cihaz yolu eşlemesi, bounds, piksel boyutu, mantıksal boyut, DPI/ölçek, rotasyon, dönüşüm ve doğruluk sınıfı.
- [ ] Monitör kimliği bulunamaz/değişirse eski ekranı yanlış eşleştirmek yerine yeni kimlik oluştur.

### 7.2 Koordinat ve zaman kuralları

- [ ] Global signed koordinatı monitör sınırında kontrol et; sonra yerel sıfır tabanlı piksele dönüştür. Sınırlar yarı açık olsun: `[left,right)` ve `[top,bottom)`.
- [ ] Monitör boşluklarını hariç tut. Aynalama/çakışma için aynı masaüstü konumunu iki kez saymayan açık politika belirle.
- [ ] Çözünürlük, rotasyon, yerleşim veya dönüşüm değişince yeni epoch aç; önceki haritayı yeniden boyutlandırma.
- [ ] Farklı epoch keşif yüzdelerini doğrudan toplama. UI'da epoch seçimi ve karşılaştırılabilir kapsam bilgisi göster.
- [ ] Monoton süreyi replay/heatmap için, UTC ankrajını takvim için kullan. Hook DWORD zamanının taşmasını ve sistem saati değişimini test et.
- [ ] Günlük toplama için kayıt anındaki saat dilimi kimliği/ofsetini tut; gün sınırı, yaz saati ve saat dilimi değişim politikasını sabitle.

### 7.3 Durum makinesi

`Stopped → Starting → Tracking ↔ Paused → Stopping → Stopped`; ayrıca `Suspended`, `CaptureUnavailable`, `StorageError`, `Recovering` durumlarını tanımla. Her geçişte hook, yeni blok, gap, UI durumu ve flush davranışını yaz.

- [ ] WTS oturum bildirimleri ve güç bildirimleriyle kilit/uyku/oturum değişimini yönet.
- [ ] Güvenli masaüstü/erişilemeyen input desktop durumlarında örnek kabulünü durdur; dönünce geçişi gap olarak işle. UAC davranışını gerçek cihazda doğrula.
- [ ] Hook sağlık kontrolünü düşük frekanslı ve ölçülmüş tasarla; hiç hareket gelmemesi tek başına hata değildir. Kesin saptanamayan kayıplarda kalite durumunu dürüst göster.
- [ ] İlk kuyruk kapasitesini örneğin 65.536 kayıtla başlat; gerçek kayıt boyutu ve tüm kuyrukların bellek bütçesini hesapla.
- [ ] Kuyruk dolarsa callback beklemesin: sayacı artır, sequence kesintisini koru, sonraki kabul edilen örnekte gap üret. Başlangıç/son kayıpları ayrıca flush et.

**Kabul:** Negatif koordinat, taşma, epoch değişimi, pause/resume ve saat değişimi testleri deterministik geçer; gap üzerinden çizgi kurulmaz.

## 8. Aşama 03 — Piksel keşfi ve hareket blokları

**Bağımlılık:** 02. **Çıktı:** Gözlemlenen/tahmini katmanlar ve sürümlü codec.

- [ ] Her monitör/epoch için 256×256 tile'lar oluştur; kenar tile'larda ekran dışı padding bitlerini sayma.
- [ ] Bir bit ilk kez 0→1 olduğunda keşif sayacını artır; dirty tile'ları ve revision bilgisini izle.
- [ ] 1080p tek tam bitset ≈253 KiB, 4K ≈0,99 MiB; tile padding, iki katman, günlük haritalar ve UI kopyalarını ayrıca bütçele.
- [ ] Gözlemlenen katmana yalnızca gerçek örneği ekle; tahmini katmana tanımlı köşe-temas kuralıyla supercover uygula.
- [ ] Gap, ekran dönemi değişimi, bekleme eşiği ve şüpheli sıçramalarda segmenti kes. Eşikler sürümlü ayar olsun; benchmark sonrası seç.
- [ ] Monitörler arası segmenti görünür alanlara kırp; boşluklara piksel yazma. Toplam mesafeyi de görünür segmentlerden hesaplama politikasını belgeye yaz.
- [ ] Günlük bitset ve günler arası OR birleşimini ayır. Gün silmede birleşim yeniden üretilebilir olsun.
- [ ] Blok başlığına magic, format sürümü, session/epoch, başlangıç zamanı/konumu, sequence aralığı, kayıt sayısı, açılmış uzunluk ve checksum ekle.
- [ ] Δt/Δx/Δy için varint ve ZigZag kodla. Özel gap/epoch marker'larını sürümlü tanımla; signed overflow'u checked arithmetic ile reddet.
- [ ] Blokları ilk olarak 1 saniye veya 64 KiB açılmış boyutta kapat; iki sınırdan önce geleni uygula. Zstd seviye 1 ile başla.
- [ ] Decoder'a maksimum açılmış boyut/kayıt sayısı, varint uzunluğu, zaman sıralaması ve koordinat sınırları koy.
- [ ] Checksum'u bozulma tespiti için kullan; kimlik doğrulama veya şifreleme yerine geçtiğini varsayma.
- [ ] Round-trip, kesilmiş blok, yanlış checksum, aşırı uzun varint, bozuk Zstd ve decompression bomb testlerini ekle.

**Kabul:** Sentetik bilinen yolların piksel sayıları tam beklenenle eşleşir. Codec kayıtları sırası/zamanıyla aynen geri üretir. Bozuk girdi crash veya sınırsız allocation oluşturmaz.

## 9. Aşama 04 — Güvenli depolama ve çökme sonrası kurtarma

**Bağımlılık:** 01 SQLCipher spike + 03. **Çıktı:** Güvenilir kalıcı veri katmanı.

### 9.1 Şema

| Tablo | Ana içerik / anahtar |
|---|---|
| `schema_migrations` | Sürüm, checksum, uygulama zamanı |
| `sessions` | Kimlik, UTC/monoton ankrajlar, kayıt modu, kapanış durumu |
| `layout_epochs`, `monitors` | Ekran düzeni sürümü ve monitör dönüşümleri |
| `trajectory_blocks` | Session+sequence benzersizliği, zaman aralığı, format, BLOB, saklama sınıfı |
| `coverage_tiles` | Gün+epoch+monitör+katman+tile benzersiz anahtarı, bitmap, revision |
| `heatmap_tiles` | Gün+epoch+monitör+tile, süre ve mesafe değerleri |
| `daily_summaries` | Gözlenen süre, boşluklar, mesafe, sayaçlar, algoritma sürümü |
| `processed_blocks` | Blok kimliği ve özet algoritma sürümü |
| `capture_gaps` | Zaman aralığı, neden, bilinen kayıp |
| `settings`, `achievements` | Sürümlü ayarlar, koşul sürümü ve dayanak |
| `maintenance_jobs` | Retention/silme/rebuild işlerinin kalıcı ilerlemesi |

- [ ] Zaman aralığı ve gün/epoch sorgularına indeks ekle; gerçek query plan ile doğrula.
- [ ] UTC zaman damgalarını INTEGER, monoton süreleri açık birimli INTEGER sakla; birim karışmasını tiplerle önle.
- [ ] Tek yazıcı connection; `foreign_keys=ON`, `journal_mode=WAL`, `synchronous=FULL`, uygun busy timeout ve bellek tabanlı temp store politikasını uygula.
- [ ] SQLCipher anahtarını ilk veri/şema erişiminden önce uygula. Anahtarı SQL/log/hata metnine sızdırma; kullanılan binding'in key API'sini tercih et.
- [ ] OS RNG'den 256-bit anahtar üret, kullanıcı kapsamında DPAPI ile koru. Anahtar dosyasını atomik yaz; DB oluşumu ile yarım başlatma durumunu yönet.
- [ ] Anahtar kaybında DB'yi otomatik sıfırlama; kullanıcıya kurtarma veya açık sıfırlama yolu sun. DPAPI dosyasını başka makineye taşımak taşınabilir yedek değildir.
- [ ] Migration'ları transaction ile uygula; eski/yeni schema uyumsuzluğunu saptayıp veri yazmayı engelle. Yükseltme öncesi tutarlı şifreli backup al.

WAL eşzamanlı okuma/yazmaya yardımcı olur fakat checkpoint ve uzun okuyucuların yönetilmesi gerekir. Çalışan DB'yi tek dosya kopyasıyla yedekleme; SQLCipher ile doğrulanmış backup akışını kullan. Seçilen SQLCipher'ın gömülü SQLite sürümünü, upstream WAL düzeltmeleri dahil kontrol et. [SQLite WAL](https://www.sqlite.org/wal.html)

### 9.2 İşlem ve kurtarma sırası

1. Hareket bloğunu transaction ile kalıcılaştır.
2. Bloktan günlük tile ve özet farklarını üret.
3. Farklar ile `processed_blocks` işaretini aynı transaction'da yaz.
4. Replay kapalıysa işlenmiş geçici bloğu sonraki güvenli temizlikte sil; açıksa retention'a bırak.
5. Açılışta işlenmemiş blokları bul ve yeniden uygula; işlenmiş blokları tekrar sayma.

- [ ] Graceful exit'te kabulü durdur, kuyrukları boşalt, son bloğu yaz ve oturumu kapat. Süre sınırı aşılırsa kapanışın eksik olduğunu işaretle.
- [ ] Crash sonrası tamamlanmamış oturum/gap bilgisi göster. RAM'de kalmış son örneklerin geri getirilemeyeceğini belgeye yaz.
- [ ] Disk dolduğunda RAM kuyruğunu büyütme; takip durumunu `StorageError` yap, kayıp aralığını bildir ve kontrollü retry sağla.
- [ ] WAL checkpoint sürelerini izle; UI sorgularını sayfala. Anahtar/koordinat içermeyen teşhis loglarını döndür.

**Kabul:** Blok yazma/özet işleme arasına zorla sonlandırma enjekte edildiğinde çift sayım yok. Yanlış anahtar, dolu disk, eksik anahtar, migration kesintisi ve bozuk blok güvenli, anlaşılır hata üretir.

## 10. Aşama 05 — Çalışan Windows prototipi

**Bağımlılık:** 00–04. **Çıktı:** P0 kurulabilir geliştirici prototipi.

- [ ] Motoru bağımsız executable olarak çalıştır; kullanıcı/oturum kapsamlı named mutex ile ikinci motoru engelle.
- [ ] Named pipe üzerinden `Hello`, `GetStatus`, `Start`, `Pause`, `Stop`, `GetLayouts`, `GetCoverageTiles` komutlarını uygula.
- [ ] Pipe ACL'sini geçerli kullanıcı/logon oturumu ile sınırla; uzak istemciyi reddet. Öngörülebilir pipe adına güvenme; sunucu örneği ve peer token/session doğrulaması ekle.
- [ ] Protokol sürümü ve mesaj uzunluğu kontrolü koy; ilk sınırlar kontrol mesajında 64 KiB, binary cevapta 4 MiB olsun. Büyük veriyi sayfala; limitleri benchmark ile ayarla.
- [ ] Basit UI: başlat/duraklat, durum, seçili ekran, keşif yüzdesi, harita ve kayıt kalitesi.
- [ ] Motorun başlatılması ile takibin başlamasını ayır; UI motoru başlatsa da ilk onay olmadan yakalama başlama.
- [ ] UI kapanınca motoru öldürmeyen süreç modeli kur; UI yeniden açıldığında mevcut motora bağlan.
- [ ] Sentetik demo verisini gerçek kayıttan görsel olarak ayır; demo modunda hook kurma.

Varsayılan named pipe güvenlik tanımı beklenenden geniş erişim verebilir; açık güvenlik descriptor kullan. Aynı kullanıcı hesabındaki zararlı süreçlere karşı tam izolasyon iddiasında bulunma. [Named pipe security](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)

**P0 kabul demosu:** Başlat → 10 dakika hareket → keşif artışı → duraklatınca sabit kalma → UI kapalıyken devam → yeniden açınca aynı veri → motor yeniden başlatılınca kalıcı keşif → kilit/uyku aralığında gap. Bu akış ekran kaydı yerine kişisel veri içermeyen test raporuyla kanıtlanabilir. P0, Windows 1.0 olarak etiketlenmez.

## 11. Aşama 06 — Heatmap, günlük özetler ve saklama

**Bağımlılık:** 05.

- [ ] 8×8 piksel hücrelerde süre ve mesafeyi ayrı dizilerde tut; tamsayı süre birimini ve mesafe precision'ını tanımla.
- [ ] Süreyi ardışık örnek zaman farkından üret; gap/uyku/kilit aralığını ekleme. Hareketsizlik için başlangıç eşiği 60 saniye; kullanıcı ayarı ve algoritma sürümüyle kaydet.
- [ ] Hareket durduğunda son örneği sonsuza dek sayma. Tek seferlik idle timer ile son sınırlı süreyi kapat; boşta sürekli DB yazma.
- [ ] Mesafeyi hücreye düşen segment uzunluğuna göre dağıt; olay sayısını yoğunluk yerine kullanma. Birim ekran pikseli olsun; fiziksel metre iddiası ekleme.
- [ ] Gün sınırını aşan süre/segmenti deterministik böl. Haftalık/aylık özetleri günlük kayıtlardan üret; keşifte toplam yerine OR kullan.
- [ ] Replay saklama temizliğini özetlerden bağımsız yap; kullanıcı replay kapattığında geçmiş için sakla/sil seçimini açıklaştır.
- [ ] Gün silme işlemini kaynak bloklar, günlük haritalar, özetler ve başarımlarla birlikte uygula.
- [ ] Birleşik keşfi kalan günlerden yeniden üret; büyük rebuild için kalıcı maintenance job kullan. Tamamlanana kadar UI'da güncelleniyor durumunu göster.
- [ ] Veri büyümesi/boş alan göstergesi ve kontrollü retention ekranı ekle; özet geçmişini sessizce silme.

**Kabul:** Aynı zaman damgalı yolun 125/1000 Hz örneklemeleri tolerans içinde benzer harita üretir; toleransı testte tanımla. Bir gün silinince yalnız o güne ait katkılar kalkar; ortak pikseller korunur. Temizlik kesilip yeniden başladığında sonuç değişmez.

## 12. Aşama 07 — Tam IPC ve süreç yaşam döngüsü

**Bağımlılık:** 05–06.

- [ ] `GetSummary`, `GetHeatmapTiles`, `QueryTrajectory`, `UpdateSettings`, `DeleteRange`, `Export`, `Import`, `Shutdown` komutlarını sürümlü şemayla ekle.
- [ ] Her isteğe request ID, timeout, typed error; sorgulara cursor/page limit, cancellation ve kaynak bütçesi koy.
- [ ] UI'ya saniyede en fazla 5–10 toplu değişiklik bildir; native olayları tek tek frontend'e yayınlama.
- [ ] Revision atlanırsa UI snapshot yenilesin. Yavaş UI istemcisinin bildirim kuyruğunu birleştir; motor verisini kaybetme.
- [ ] UI bağlantısı kopunca sorguyu iptal et; motor/DB yazımı devam etsin. Motor çökerse UI sınırlı retry ve görünür hata sunsun.
- [ ] UI–motor sürüm uyuşmazlığında açık güncelleme mesajı ver; uyumsuz mesajla veri değiştirme.
- [ ] Tepsi menüsüne aç, başlat/duraklat, takip durumu ve tamamen çık ekle. Explorer yeniden başlayınca ikonu geri kaydet.
- [ ] Autostart kullanıcı seçimiyle motoru oturum açılışında başlatsın; kayıt tercihini ve güvenli başlama politikasını uygula. Kaldırmada autostart kaydı temizlensin.
- [ ] İkinci UI açılışında mevcut pencereye odaklan; iki motor yarışını ve aynı DB'nin iki yazıcıyla açılmasını önle.

**Kabul:** Yetkisiz/uzak istemci, büyük mesaj, kopmuş bağlantı, IPC sürüm farkı, tekrarlı açılış ve yavaş UI senaryoları kontrollü sonuç verir.

## 13. Aşama 08 — Üretim arayüzü ve görselleştirme

**Bağımlılık:** 06–07.

### 13.1 Ekranlar

- [ ] Onboarding: ne toplandığı, yerel saklama, açık kayıt tercihi ve isteğe bağlı replay.
- [ ] Genel bakış: bugün/toplam, keşif, mesafe, kayıtlı süre, eksik süre ve motor durumu.
- [ ] Keşif: monitör/epoch/tarih filtreleri, gözlemlenen/tahmini geçişi, zoom/pan ve açıklamalı oran.
- [ ] Heatmap: süre/mesafe seçimi, renk ölçeği, doğrusal/log gösterim, zaman filtresi.
- [ ] Replay: zaman çizgisi, hız, bekleme atlama, boşluk işaretleri ve kayıt bulunmayan dönemler.
- [ ] Geçmiş/karşılaştırma: gün/hafta/ay, karşılaştırılabilir ekran dönemleri ve kalite açıklaması.
- [ ] Başarımlar: koşul, kullanılan metrik, kazanılma ve veriler silinince güncellenme davranışı.
- [ ] Ayarlar: takip, replay retention, autostart, tema, veri yönetimi, güncelleme ve teşhis.
- [ ] Tüm ekranlarda yükleniyor/boş/hata/çevrimdışı motor durumları; tekrar deneme ve erişilebilir açıklamalar.

### 13.2 Render talimatları

- [ ] Bitset tile'larını uygun texture biçimine dönüştür; yalnız dirty tile upload et. Cache'i byte bütçesi ve LRU ile sınırla.
- [ ] Zoom seviyesine göre detay seç; bütün geçmişi tek vertex buffer'a yükleme.
- [ ] Renk/bulanıklığı render aşamasında uygula; kaynak ölçümü değiştirme. Renk paletini renk görme farklılıkları için test et.
- [ ] WebGL context loss sonrası kaynakları yeniden oluştur; GPU yoksa Canvas2D'de sınırlı ama anlaşılır görünüm sun.
- [ ] Arayüz gizli/minimize iken animasyonu durdur; pencere kapanınca süreç ve GPU kaynaklarını bırak.
- [ ] Klavye gezinmesi, görünür focus, ekran okuyucu etiketleri, reduced motion, %200 UI ölçekleme ve Türkçe/İngilizce metin altyapısı ekle.

**Kabul:** Demo ve gerçek kayıtla tüm ekranlar kullanılabilir; UI donmadan büyük tarih aralığı yüklenir; hassas veri genel loglara düşmez; klavye ile temel işlemler tamamlanır.

## 14. Aşama 09 — Replay, arama ve ürün özellikleri

**Bağımlılık:** 08.

- [ ] Zaman indeksinden yalnız gereken blokları oku; worker'da aç ve görünür pencere kadar prefetch et.
- [ ] 1×, 2×, 5×, 10× oynatma, duraklat, sürükleyerek seek ve ayrı bekleme atlama seçeneği ekle.
- [ ] Seek önceki decode işini iptal etsin; eski isteğin sonucu yeni sahneyi bozmasın.
- [ ] LOD/path sadeleştirmesi yalnız görüntüleme verisine uygulansın; keşif hesabı ve export kaynağını değiştirmesin.
- [ ] Monoton zamanla oynat; gap'te çizgi üretme, ekran dönemi değişiminde uygun düzene geç.
- [ ] Başarımları sürümlü deterministik kurallarla uygula; örneğin gözlemlenen 1.000 farklı piksel ve aynı epoch'ta %1 keşif. Eksik kaydı tam gün aktivite sayma.
- [ ] Karşılaştırmalarda cihaz raporlama hızı ve kayıt boşluklarını göster; farklı kapsamları aynı yüzdeymiş gibi sıralama.

**Kabul:** Replay sistem imlecini hareket ettirmez. Zaman sıçramaları doğru bloğu açar; sınırlı bellekle 30 günlük sentetik kayıt oynatılır. Başarımlar silme/rebuild sonrası yeniden hesaplanır.

## 15. Aşama 10 — Dışa aktarma, yedekleme ve güvenlik

**Bağımlılık:** 09.

- [ ] CSV günlük özet, JSON metadata, PNG harita ve sürümlü PixelTrail arşivi biçimlerini tanımla. Koordinat içeren export'un hassasiyetini işlem sırasında açıkla.
- [ ] CSV'deki kullanıcı kaynaklı metinlerde spreadsheet formula injection önlemi uygula.
- [ ] Taşınabilir tam yedek için doğrulanmış SQLCipher export/rekey akışı kullan; kullanıcı parolası, salt/KDF parametreleri ve doğrulama formatını belgeleyip round-trip test et. Kendi kripto algoritmanı tasarlama.
- [ ] Export'u tutarlı snapshot'tan geçici hedefe yaz, başarıda atomik tamamla; yarım dosyayı bitmiş gibi sunma.
- [ ] İçe aktarmayı staging DB'de doğrula; format/schema, checksum, boyut, koordinat, zaman ve açılmış veri limitlerini uygula.
- [ ] Arşiv path traversal, mutlak path, symlink ve duplicate kayıt sorunlarını reddet; aynı arşivin ikinci importunda çift sayımı önle.
- [ ] Import sırasında izlenen verinin nasıl birleşeceğini açıkla; session/layout kimliklerini çakıştırma. İşlem ortasında kesilirse canlı DB tutarlı kalsın.
- [ ] Tauri capability ve CSP'yi minimum izinlerle kur; paketlenmiş yerel içerik dışında web içeriği yükleme. Frontend'e genel shell/SQL/dosya erişimi verme.
- [ ] Rust tarafında tüm argümanları doğrula; JS doğrulamasını güvenlik sınırı kabul etme.
- [ ] Kullanıcı onayıyla üretilen teşhis paketinde koordinat, anahtar, kullanıcı adı ve dosya yollarını ayıkla.
- [ ] “Tüm verilerimi sil” akışında motoru durdur, bağlantıları kapat ve yalnız uygulama veri dizinini doğrulayarak temizle. Kullanıcı export'larını sessizce silme.
- [ ] SSD/yedek üzerinde fiziksel izsiz silme garantisi verme; uygulama içi erişimden kaldırma ve fiziksel silme sınırlarını gizlilik belgesinde açıkla.

**Kabul:** Başka temiz kullanıcı ortamında parola ile portable backup geri yüklenir. Bozuk/zararlı arşiv canlı veriyi değiştirmez. Kapsam dışı dosyaya okuma/yazma olmaz.

## 16. Aşama 11 — Doğruluk, performans ve dayanıklılık kapısı

**Bağımlılık:** 00–10. Ölçümler geliştirme boyunca yapılır; bu aşama sürüm kabulüdür.

Referans ortam: 16 GB RAM, SSD, entegre GPU; 1080p ve iki 4K; %100/%150/%200 ölçekleme. CPU oranında bir mantıksal çekirdek %100'dür. Release binary kullan; derleyici/DB/OS/cihaz sürümlerini kaydet. Aşağıdakiler henüz elde edilmiş sonuçlar değil, hedeflerdir.

| Ölçüm | Hedef | Yöntem |
|---|---|---|
| Boşta motor CPU | Ortalama ≤%0,1 | 5 dk ısınma + 15 dk ölçüm |
| 1.000 olay/sn, kayıt+şifreleme | Ortalama ≤%2 | 10 dk deterministik hareket |
| 8.000 olay/sn sentetik stres | Ortalama ≤%10 | 10 dk; kuyruk ve heap sınırlı |
| Callback süresi | p99 ≤10 µs | Düşük ek yüklü örnekleme; probe giderini raporla |
| Callback → işleme | p99 ≤10 ms | Monoton zaman ölçümü |
| İki 4K motor belleği | ≤64 MiB | Private bytes ve çalışma setini ayrı raporla |
| UI açık toplam bellek | ≤300 MiB başlangıç bütçesi | WebView2 dahil süreç ağacı |
| Replay kare süresi | p95 ≤16,7 ms | Sabit viewport ve fixture tanımla |
| 30 günlük kayıtta seek | p95 ≤200 ms | Soğuk/sıcak cache ayrı |
| Günlük özet sorgusu | p95 ≤100 ms | 30 günlük sabit veri seti |
| Normal yükte uygulama kaybı | 0 | Sequence/kuyruk sayaçları |
| Kalıcılaştırma gecikmesi | p99 ≤2 sn | Örnek kabulünden commit'e |
| Boşta disk yazımı | Bekleyen veri yoksa periyodik DB yazımı yok | WAL ve process I/O izle |

- [ ] Aynı testleri en az üç kez çalıştır; ortalama ve p95/p99 için örnek sayısını belirt.
- [ ] 30 günlük fixture boyutunu event rate, günlük aktif süre, hareket biçimi, replay modu ve sıkıştırma oranıyla sabitle.
- [ ] Motor sentetik testi, gerçek OS yakalama ve UI+depolama uçtan uca testini ayrı raporla.
- [ ] 125/1000/8000 Hz cihaz, touchpad, kalem; hızlı çapraz, daire, sürükleme ve cursor warp senaryolarını çalıştır. Donanım bulunmazsa sentetik testle eşdeğer olduğunu söyleme.
- [ ] Monitör sök/tak, rotasyon, DPI, birincil ekran değişimi, aynalama, RDP, kilit, uyku, UAC ve hızlı kullanıcı değişimi matrisi çalıştır.
- [ ] Yavaş/dolu disk, kayıp anahtar, eski schema, yanlış sürüm, yarım migration, bozuk import ve sıkıştırılamayan veri testlerini çalıştır.
- [ ] Her transaction sınırında process kill testi; VM tabanlı güç kesintisi benzetimi ve en az 24 saat soak testi yap.
- [ ] Toplam disk yazımı, DB büyümesi, WAL büyümesi ve enerji etkisini ayrı ölç; uygulama açık/kapalı karşılaştırması yap.
- [ ] Açık kritik/yüksek hata kalmasın. Karşılanmayan hedef için ölçüm ve kapsam değişikliği kaydı olmadan kapıyı geçme.

**Kabul:** `docs/verification/release-candidate.md` tüm sonuçları ve donanım sınırlamalarını içerir; hedeflerin her birinin kanıt dosyası vardır.

## 17. Aşama 12 — Kurulum, güncelleme ve sürüm otomasyonu

**Bağımlılık:** 11.

- [ ] NSIS kullanıcı kurulumuna UI executable, bağımsız motor ve SQLCipher/crypto runtime bağımlılıklarını ekle. Motorun UI process child yaşamına bağlanmadığını doğrula.
- [ ] WebView2 eksik/kurulu/çevrimdışı durumları için installer davranışını test et; çevrimdışı paket politikasını belgeye yaz.
- [ ] Temiz Windows VM'de yönetici olmadan kurulum, çalıştırma, yükseltme ve kaldırma yap.
- [ ] Binary ve installer için Authenticode sertifikası/signing hizmeti seç; maliyet/hesap hazırlığını açık görev olarak izle.
- [ ] Güncelleme manifest ve paket imzalarını Tauri updater ile üret; updater anahtarını Authenticode sertifikasından ayrı yönet. Private key'i repo/loglara koyma.
- [ ] Güncelleme kontrolünü opt-in veya manuel yap. Replay/koordinat verisi gönderme; yalnız gerekli sürüm/platform isteklerini belgeye yaz.
- [ ] Güncellemeden önce motorla kontrollü durdur/flush el sıkışması yap; çalışan binary'yi gelişigüzel değiştirme.
- [ ] UI, motor ve schema sürümünü birlikte yönet. Migration geri uyumlu değilse eski binary'ye dönmenin DB'yi bozmasını engelle; doğrulanmış backup ile kurtarma planı sun.
- [ ] Paket SHA-256, dependency/lisans listesi, SBOM, changelog, build sürümleri ve test raporu üret.
- [ ] Kaldırmada süreçleri, tepsiyi ve autostart'ı temizle; kullanıcı verisini sakla/sil seçimini açık sun.
- [ ] Güncelleme sunucusu/hosting adresini ürün sahibi belirlesin; URL, yayın yetkisi ve signing sırları hazır değilse yayın görevini tamamlandı sayma.

Tauri updater kendi imza mekanizmasını kullanır; anahtar üretimi, public key ve yayın artifact'lerini resmi akışa göre uygula. [Tauri updater](https://v2.tauri.app/plugin/updater/)

**Kabul:** N−1 → N güncellemesi, geçersiz imza, kesilmiş indirme, rollback/kurtarma ve uninstall temiz VM'de test edilmiş; signed release artifact hazır.

## 18. Aşama 13 — Windows 1.0 teslimi ve bakım

**Bağımlılık:** 12.

- [ ] README: kurulum, geliştirme, build/test, mimari ve veri dizini.
- [ ] Kullanıcı kılavuzu: takip izinleri, ekran dönemleri, tahmini/gözlemlenen farkı, replay, export ve silme.
- [ ] Gizlilik belgesi: toplanan/toplanmayan alanlar, yerel şifreleme, saklama ve güncelleme ağı.
- [ ] Sorun giderme: motor bağlantısı, hook, WebView2, kayıp anahtar, disk dolması, bozuk DB ve kurtarma.
- [ ] İlk çalıştırma turunu temiz kullanıcı hesabında dene; geliştirici araçları olmayan makinede kurulum yap.
- [ ] Pilot kullanıcı testlerinde bulunan veri kaybı, performans ve anlaşılabilirlik sorunlarını çöz; gerçek veri otomatik toplama.
- [ ] Desteklenen Windows build listesi, bilinen sınırlamalar, imzalı kurulum ve sürüm notlarını birlikte yayınla.
- [ ] Hata raporu şablonu, güvenlik bildirim kanalı ve sürüm sonrası hotfix sürecini tanımla.
- [ ] Bağımlılık/güvenlik güncelleme kontrolünü düzenli iş yap; güncellemede codec/schema geçmiş uyumluluk fixture'larını koru.

**W1 kabul:** Aşağıdaki final kontrolün tüm Windows maddeleri işaretli ve kullanıcıya teslim edilebilir imzalı sürüm var.

## 19. Aşama 14 — macOS, Linux/X11 ve Wayland

**Bağımlılık:** Ortak platform arayüzleri 02'de hazır; uygulama W1 sonrasında. Platform fizibilitesini ortak modeli değiştirebilecek riskler için erken araştırabilirsin; Windows prototipini buna bağımlı yapma.

### macOS

- [ ] Güncel resmi Quartz Event Tap ve izin belgelerini uygulama öncesi doğrula.
- [ ] Listen-only hareket/sürükleme yakalama, izin reddi/iptali, tap timeout ve yeniden etkinleştirme durumlarını uygula.
- [ ] Retina/mixed-DPI dönüşümleri ve ekran dönemlerini gerçek cihazda test et.
- [ ] Keychain anahtar depolama, kullanıcıya sınırlı Unix domain socket ve menü çubuğu kontrolü ekle.
- [ ] Apple Silicon/Intel desteğini ayrı doğrula; Developer ID, notarization ve imzalı güncelleme akışını hazırla.

### Linux/X11

- [ ] XI2 bildirimleriyle tetiklenen XIQueryPointer örneklemesini 125–250 Hz sınırıyla ölç; kayıt kaynağını örneklenmiş olarak etiketle.
- [ ] Çoklu monitör, dönüş ve ölçek davranışını desteklenen masaüstlerinde doğrula.
- [ ] Secret Service varsa anahtar sakla; yoksa açık parola tabanlı mod veya takip engeli sun, düz metne sessiz geçme.
- [ ] Unix socket izinleri/peer credentials, tray desteği, kullanıcı autostart ve paket formatlarını test et.

### Wayland

- [ ] Compositor/sürüm/yetenek matrisi oluştur; her entegrasyonun resmi API ve izin davranışını güncel kaynakla doğrula.
- [ ] Yalnız desteklenen ortamlarda pasif global takip sun; standart wl_pointer, XWayland veya InputCapture'ı otomatik evrensel çözüm kabul etme.
- [ ] Destek yoksa geçmiş görüntüleme ve açık etiketli uygulama içi takip modu sun.
- [ ] Root, `/dev/input` veya koruma aşma üzerinden alternatif kurma.

**X1 kabul:** Her desteklenen platformda W1'in uygulanabilir doğruluk, depolama, gizlilik, performans ve paket testleri geçer. Wayland destek sınırı ürün sayfasında görünürdür. Test edilmemiş platform kutusu açık kalır.

## 20. Gereksinim → teslim kanıtı matrisi

| ID | Gereksinim | Aşama | Zorunlu kanıt |
|---|---|---|---|
| R01 | İzinli Windows hareket yakalama | 01–02 | Cihaz/DPI ve durum matrisi |
| R02 | Gözlemlenen ve tahmini kapsama | 03 | Golden yol/piksel testleri |
| R03 | Sınırlı RAM ve görünür kayıp | 02,11 | Overflow ve stress raporu |
| R04 | Kayıpsız kabul edilmiş yörünge | 03–04 | Codec round-trip ve sequence raporu |
| R05 | Şifreli kalıcılık/anahtar | 01,04 | Yanlış anahtar, WAL ve DPAPI testleri |
| R06 | Crash recovery/çift sayım yok | 04,11 | Fault injection raporu |
| R07 | Süre/mesafe heatmap | 06 | Frekans bağımsızlığı ve idle testleri |
| R08 | Günlük/haftalık/aylık geçmiş | 06,08 | Gün sınırı/epoch testleri |
| R09 | UI kapalıyken bağımsız motor | 05,07 | Süreç ağacı ve yeniden bağlanma testi |
| R10 | Replay/seek | 09,11 | Golden zaman ve gecikme ölçümü |
| R11 | Saklama/silme | 06,10 | Rebuild ve kesinti sonrası doğruluk |
| R12 | Güvenli IPC/UI | 07,10 | ACL, kötü mesaj, capability kontrolü |
| R13 | Export/import/backup | 10 | Başka ortamda round-trip, kötü arşiv testi |
| R14 | Başarımlar/karşılaştırma | 09 | Koşul ve veri silme testleri |
| R15 | Performans/enerji | 11 | Tekrarlanabilir benchmark raporu |
| R16 | Kurulum/güncelleme | 12 | Temiz VM ve imza doğrulama |
| R17 | Kullanılabilirlik/belge | 08,13 | Erişilebilirlik ve pilot kontrolü |
| R18 | Çoklu platform | 14 | Her OS için destek/test matrisi |

## 21. Final tamamlanma kontrolü

### Windows 1.0 — %100 kontrolü

- [ ] R01–R17 uygulanmış ve kanıtları mevcut.
- [ ] Hiçbir zorunlu özellik stub, TODO, demo verisi veya sahte başarı cevabına bağlı değil.
- [ ] Normal yükte kayıp yok; beklenmeyen kayıp kullanıcıya kalite bilgisi olarak yansıyor.
- [ ] Gizlilik varsayılanları, kilit/uyku, anahtar ve gün silme davranışı doğrulanmış.
- [ ] Performans hedefleri ölçülmüş; açık kritik/yüksek hata yok.
- [ ] UI kapalıyken WebView süreçleri yok; motor bellek/disk sınırları içinde.
- [ ] İmzalı kurulum, yükseltme, geri kurtarma ve kaldırma temiz makinede geçiyor.
- [ ] Kullanıcı ve geliştirici belgeleri sürümle eşleşiyor.
- [ ] Nihai sürüm artifact'i, checksum, lisanslar ve test raporu teslim edilmiş.

### Projenin çoklu platform kapsamı — %100 kontrolü

- [ ] Windows 1.0 kontrolü tamam.
- [ ] R18, macOS ve X11 paketleri tamam; Wayland doğrulanmış yetenek matrisiyle teslim edilmiş.
- [ ] Her platformun anahtar deposu, izin yaşam döngüsü ve güncellemesi test edilmiş.
- [ ] Desteklenmeyen ortamların davranışı belgelenmiş; destek iddiası gerçek test kapsamını aşmıyor.

## 22. İlk uygulama oturumunun somut iş sırası

1. Aşama 00 kapsam belgelerini ve repo iskeletini oluştur.
2. Toolchain sürümlerini doğrula/sabitle; boş motor ve Tauri UI build'ini çalıştır.
3. SQLCipher spike'ını temiz build ile doğrula; anahtar/WAL testini ekle.
4. Windows hook deneyi ve signed koordinat fixture'larını oluştur.
5. Ekran/oturum/zaman sözleşmesini sabitle; gap ve bounded kuyruk akışını kur.
6. Bitset ve codec çekirdeğini uygulayıp doğruluk testlerini geçir.
7. Şifreli storage, idempotent özetleme ve crash recovery'yi bağla.
8. Minimum IPC ve basit keşif ekranını ekle; P0 kabul demosunu çalıştır.
9. Ardından 06–13 sırasını izleyerek Windows 1.0'ı teslim et.
10. Windows kapısı kapandıktan sonra platform testleriyle 14'ü tamamla.

Bu dosyanın hazırlanması uygulamanın geliştirildiği anlamına gelmez. Başlangıç durumu: bütün uygulama görevleri açık; mevcut kaynak belge `Özet.txt` ve bu yol haritasıdır.
