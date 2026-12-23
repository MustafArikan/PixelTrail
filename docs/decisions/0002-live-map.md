# 0002: Canlı harita, heatmap, replay ve silme

Tarih: 2026-12-23

1. **Haritayı ekran kartı çiziyor (WebGL2).** Önceden her karede Rust tüm haritayı küçültüyordu; 4K bir monitörde 254 ms sürüyordu. Artık harita bir kez yükleniyor, yeni adımlar yerinde ekleniyor. Canvas2D yedeği yok: WebGL2 yoksa pencere bunu söyler, kayıt etkilenmez.
2. **Canlı konum ayrı kanaldan geliyor.** Veritabanı saniyede bir yazılıyor, bu canlı hissettirmiyor. Kaydedici her konumu `$XDG_RUNTIME_DIR/pixeltrail-live.sock` üzerinden açık pencereye yollar. Okumayan pencere düşürülür, kayıt beklemez. Windows'ta pencere imleci kendisi okur.
3. **Heatmap 8x8 piksellik hücrelerde** süre ve mesafe tutar. Bir bekleme en fazla 60 saniye sayılır. Renk ölçeği logaritmiktir.
4. **Replay varsayılan kapalı.** Açılırsa tam yol 30 gün saklanır.
5. **Silmek için kaydedici durdurulur**, silinir, veritabanı dosyası yeniden yazılır ve çalışıyorsa kaydedici yeniden başlar. Aksi halde bellekteki harita silinen günü geri yazardı.
6. **Ekranlar gerçek boyutlarıyla, bir masada çiziliyor** (Mustafa). Boyut ve laptop bilgisi pencere açılınca GNOME'dan okunur, saklanmaz. Yan yana ve üst üste düzen korunur; ama boylar farklı olduğundan, bir ekrandan diğerine geçen iz aynı hizada devam etmeyebilir. Boyutunu bildirmeyen ekran (Windows'ta şimdilik hepsi) çözünürlüğüne göre çizilir. Yerleşimi motor hesaplar; pencere ve üst bardaki mini harita aynı masayı gösterir. Laptop masada durur. Veri klasöründe `laptop-on-stand` adlı bir dosya varsa arkası standla kaldırılmış, ekranı monitörlerle hizalı, klavyesi öne eğimli çizilir; bu bilerek arayüzde yok (Mustafa).
7. **Şema 2.** Eski geçmiş ilk açılışta yükseltilir. Eski sürüm bu dosyayı artık açamaz.
