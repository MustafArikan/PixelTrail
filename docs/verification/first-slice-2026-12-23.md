# İlk dilim doğrulaması, 2026-12-23

Ortam: Fedora 45, GNOME Shell 51.2, Rust 1.100.1. Uçtan uca testler izole, ekransız bir GNOME oturumunda sanal imleçle yapıldı.

| Kontrol | Sonuç |
|---|---|
| 10 piksel aralıklı 101 hareket | 101 gözlemlenen piksel, 1001 piksellik tahmini çizgi (beklenen sayılar) |
| İki monitörde 810 hareketlik gezinti | Uygulama içi kayıp 0 |
| Arayüzden başlatma, pencereyi kapatma | Kayıt sürdü, `pixeltrail stop` ile kaydederek durdu |
| Başka istemciden veri gönderme | Reddedildi |
| İkinci motor | Reddedildi |
| Yanlış anahtar, düz SQLite ile açma | Okunamadı, dosya değişmedi |

Denenmedi: gerçek masaüstü oturumu, kilit ve uyku, kesirli ölçekte uçtan uca kayıt, performans hedefleri, uzun süreli çalışma. Windows yakalama kodu yalnızca tip kontrolünden geçti; Windows'ta derlenmedi ve çalıştırılmadı.

Not: İmleç sol üst sıcak köşeden kalkarken GNOME ilk hareketin bir eksenini durdurabiliyor. Kaydedilen, imlecin gerçek konumudur.
