# 0001: İlk çalışan dilim

Tarih: 2026-12-23

1. **GNOME/Wayland ilk hedeflere eklendi.** Wayland global imleci uygulamalara vermez. Konumu GNOME Shell eklentisi okur ve oturum veri yoluyla motora gönderir. Eklenti yalnızca motor takip ederken çalışır. Kilit ekranında GNOME onu kapatır. Motor, hareket verisini yalnızca GNOME Shell'den kabul eder.
2. **Hareket blokları yok, haritalar doğrudan yazılıyor.** Değişen parçalar saniyede bir tek işlemde kaydedilir. Bit haritası aynı veriyle tekrar yazılınca değişmediği için çift sayım olmaz. Çökmede en fazla son saniye kaybolur. Replay eklenince blok biçimi gerekecek.
3. **Anahtar işletim sisteminin anahtar deposunda.** Linux'ta Secret Service, Windows'ta Credential Manager. Yol haritasındaki ayrı DPAPI dosyasının yerine geçer.
4. **Arayüzün Rust tarafı veritabanını doğrudan okuyor.** Web tarafının erişimi yok, yalnızca dört komut çağırabilir. Yol haritasındaki ayrı IPC sorgu katmanı, heatmap ve replay sorguları gelene kadar ertelendi.
5. **Kayıt süreci aynı programın penceresiz hali** (`pixeltrail-desktop track`). Pencere kapanınca kayıt sürer.
