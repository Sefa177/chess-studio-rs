# Chess Studio (Rust)

Stockfish ile oynayabileceğin veya PGN oyunlarını analiz edebileceğin, Windows ve Linux için satranç uygulaması.
Stockfish motoru yayınlanan uygulama dosyalarının **içine gömülüdür**: ayrıca bir şey kurmana gerek yok.

## İndirme
**[Releases](../../releases)** sekmesinden işletim sistemine uygun dosyayı indir:
- Windows: `ChessStudio.exe`
- Linux x86-64: `ChessStudio` dosyasını çalıştırmadan önce `chmod +x ChessStudio` komutunu uygula.

> Windows "Bilgisayarınızı korudu" (SmartScreen) uyarısı verirse: **Ek bilgi → Yine de çalıştır**.
> Uygulama imzalı olmadığı için bu uyarı normaldir.

## Özellikler
- **Stockfish'e karşı oyna**: ELO ayarı (1320-3190), Beyaz veya Siyah olarak, tıkla-oyna veya sürükle-bırak, piyon terfi seçimi
- Canlı **değerlendirme çubuğu** (mat tespitiyle), alınan taşlar ve materyal farkı (`+3`)
- İpucu oku, tahtayı çevirme, son hamle ve şah vurgusu
- **FEN kopyala**, **FEN / PGN yapıştır** penceresi
- **Geri al**, incelemede **buradan oyna** ve **hataları tekrar çöz**
- Üç kez tekrar ve 50 hamle kuralıyla beraberlik
- **PGN inceleme**: arka planda Stockfish analizi (MultiPV 2) ve hamle sınıflandırması:
  Muhteşem `!!`, Harika `!`, En iyi `★`, Hatalı `?!`, Yanlış `?`, Büyük hata `??`, Kurnaz `!?`
- Karelerde hamle rozetleri, en iyi hamle oku, Beyaz ve Siyah için **doğruluk %**, tıklanabilir hamle listesi
- "Muhteşem" hamle için gerçek bir taş feda etmek gerekir (statik takas değerlendirmesi), eşit takaslar asla muhteşem sayılmaz
- Üretilmiş ses efektleri (hamle, alma, şah, rok, oyun sonu) ve sessiz modu
- İsteğe bağlı **Özel Stockfish seç...** düğmesi

## Arayüz düzeni
Solda değerlendirme çubuğu, ortada tahta (üstte ve altta alınan taşlar, en üstte durum satırı).
Sağ panelde: motor adı, ELO kaydırıcısı, taraf seçimi / yeni oyun / çevir, PGN ve FEN düğmeleri, ses ve ipucu düğmeleri,
inceleme istatistikleri ve kaydırılabilir hamle listesi.

## Klavye kısayolları
| Tuş | İşlev |
|---|---|
| `F` | Tahtayı çevir |
| `H` | İpucu oku (oyun) / ok modu (inceleme) |
| `M` | Sesi aç / kapat |
| `Esc` | Seçimi / terfiyi iptal et |
| `Sol` / `Sağ` | Önceki / sonraki hamle (inceleme) |
| `Home` / `End` | İlk / son konum (inceleme) |

## Nasıl çalışır?

### 1. Stockfish ile iletişim (UCI)
Stockfish ayrı bir program olarak başlatılır ve metin komutlarıyla konuşulur (UCI protokolü):
- `position fen ...` ile konum verilir, `go movetime ...` ile düşünmesi istenir, cevap `bestmove` satırıdır.
- Zayıflatma için `UCI_LimitStrength` ve `UCI_Elo` ayarları kullanılır (1320-3190).
- Analizde `MultiPV 2` ile en iyi **iki** hat alınır. İkinci hat "Harika" hamleyi bulmak için gerekir.
- Motor ayrı bir iş parçacığında (thread) çalışır, arayüz hiç donmaz. Her yeni oyun / PGN bir "nesil" numarası alır,
  eski cevaplar bu numaraya bakılarak çöpe atılır.
- Windows'ta motor `CREATE_NO_WINDOW` ile açılır, böylece siyah konsol penceresi görünmez.

### 2. Stockfish uygulamaya nasıl gömüldü?
- GitHub Actions (`.github/workflows/release.yml`) `v*` etiketi gelince Windows ve Linux sürümlerini oluşturur.
- Resmi Stockfish (`sf_19`, universal x86-64) platforma uygun biçimde indirilip `assets/stockfish.exe` (Windows) veya `assets/stockfish` (Linux) olarak kaydedilir.
- `include_bytes!` motoru derleme sırasında uygulama dosyasının içine koyar. Bu yüzden dosya yaklaşık 100 MB'tır.
- Program açılınca motoru geçici klasöre çıkarır ve oradan başlatır. Linux'ta çıkarılan motor çalıştırılabilir olarak ayarlanır.

### 3. Kazanma olasılığı ve doğruluk
Değerlendirme (centipawn) şu formülle kazanma yüzdesine çevrilir:

`kazanma% = 50 + 50 * (2 / (1 + e^(-0.00368208 * cp)) - 1)`

Bir hamlede oyuncunun kaybı = hamleden önceki kazanma% − hamleden sonraki kazanma%.
Her hamlenin doğruluğu:

`doğruluk = 103.1668 * e^(-0.04354 * kayıp) - 3.1669` (0 ile 100 arasına sıkıştırılır)

Beyaz ve Siyah'ın doğruluk yüzdesi, kendi hamlelerinin doğruluklarının ortalamasıdır.

### 4. Hamle sınıflandırması
| Sınıf | Koşul |
|---|---|
| Büyük hata `??` | kayıp ≥ 20 |
| Yanlış `?` | kayıp ≥ 10 |
| Hatalı `?!` | kayıp > 5 |
| Muhteşem `!!` | kayıp ≤ 5, konum çok kazanılmış değil (< %80), hamleden sonra en az %45 ve gerçek bir **taş feda etme** |
| Harika `!` | motorun en iyi hamlesi; ikinci en iyi hat en az 16,5 kazanma puanı daha kötü, hamle öncesi kazanma olasılığı %88'in altında ve sonrası en az %55; basit geri alışlar ve yasal hamle sayısı 2 veya daha az olan zorunlu hamleler sayılmaz |
| En iyi `★` | motorun en iyi hamlesi |
| Kurnaz `!?` | "İyi" veya "Hatalı" hamle, taş feda etme, çatal veya mat tehdidi kurar; motorun en iyi hamlesi aynı türde tehdit değildir. Geri çekilmeler, terfiler ve basit geri almalar sayılmaz |

**Taş feda etme kontrolü (SEE, statik takas değerlendirmesi):** Hamle sonrası rakip, o karede yapılacak en iyi
takas dizisinden en az 2 puan materyal kazanıyorsa hamle bir fedadır. Piyon ve şah hamleleri, terfi ve bir önceki
hamleye yapılan karşılık alışları fedadan sayılmaz. Böylece eşit takaslar yanlışlıkla "Muhteşem" olmaz.

### 5. Kod yapısı (`src/main.rs`)
- **Satranç matematiği**: kazanma%, doğruluk, SEE, materyal (`shakmaty` kütüphanesi kuralları ve hamle üretimini yapar)
- **Ses**: `synth()` sinüs dalgası ve gürültüyle sesleri bellekte üretir, `rodio` çalar
- **Motor thread'i**: UCI konuşması ve analiz
- **Arayüz**: `eframe` / `egui` ile tahta, paneller ve girdi işleme
- **PGN**: `pgn-reader` ile okunur, yalnızca ana hat alınır (varyantlar atlanır)

## Bilinen sınırlamalar
- Taş sembolleri sistem yazı tipine bağlıdır (Windows'ta Segoe UI Symbol).

## Derleme
Windows derlemesinde `assets/stockfish.exe`, Linux derlemesinde `assets/stockfish` gömülür.
Yerelde platforma uygun dosya yoksa boş bir yer tutucu oluşturulur (o zaman **Özel Stockfish seç...**
ile kendi motorunu göster). `cargo build --release` ile Windows'ta
`target/release/ChessStudio.exe`, Linux'ta `target/release/ChessStudio` oluşur. Yeni sürüm için
`v3.4.0` gibi bir etiket gönder:

```
git tag v3.4.0 && git push origin v3.4.0
```

Stockfish GPLv3 lisanslıdır (https://stockfishchess.org).
