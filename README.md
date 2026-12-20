# Chess Studio (Rust) v3.9.0

Stockfish ile oynayabileceğin veya PGN oyunlarını analiz edebileceğin, Windows, Linux ve macOS için satranç uygulaması.
Stockfish motoru yayınlanan uygulama dosyalarının **içine gömülüdür**: ayrıca bir şey kurmana gerek yok.

## İndirme
**[Releases](../../releases)** sekmesinden işletim sistemine uygun dosyayı indir:
- Windows: `ChessStudio.exe`
- Linux x86-64: `ChessStudio` dosyasını çalıştırmadan önce `chmod +x ChessStudio` komutunu uygula.
- macOS Apple Silicon: `ChessStudio-macos-arm64`
- macOS Intel: `ChessStudio-macos-x64`

macOS'ta indirilen dosyayı Terminal'den çalıştır:

```
chmod +x ChessStudio-macos-arm64
./ChessStudio-macos-arm64
```

Intel Mac'te `ChessStudio-macos-arm64` yerine `ChessStudio-macos-x64` kullan. Uygulama imzasız olduğu için Gatekeeper engellerse Finder'da dosyaya Control-tıklayıp **Aç**'ı seç.

> Windows "Bilgisayarınızı korudu" (SmartScreen) uyarısı verirse: **Ek bilgi → Yine de çalıştır**.
> Uygulama imzalı olmadığı için bu uyarı normaldir.

## Özellikler
- **Stockfish'e karşı oyna**: ELO ayarı (1320-3190), Beyaz veya Siyah olarak, tıkla-oyna veya sürükle-bırak, piyon terfi seçimi
- Canlı **değerlendirme çubuğu** (mat tespitiyle), alınan taşlar ve materyal farkı (`+3`)
- İpucu oku, tahtayı çevirme, son hamle ve şah vurgusu
- **FEN kopyala**, **FEN / PGN yapıştır** penceresi
- **Geri al**, incelemede **buradan oyna** ve **hataları tekrar çöz**
- Üç kez tekrar ve 50 hamle kuralıyla beraberlik
- **PGN inceleme**: Stockfish MultiPV 2 (hızlı derinlik 18, derin derinlik 22) ve chess.com tarzı hamle sınıflandırması
- Karelerde hamle rozetleri, en iyi hamle oku, Beyaz ve Siyah için **doğruluk %**, tıklanabilir hamle listesi
- CC0 açılış kitabı: pozisyon/transpozisyon lookup, oyundaki en derin ECO ve açılış adı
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
- İncelemede `MultiPV 2` ile en iyi iki hat alınır; varsayılan hızlı derinlik 18, derin mod 22'dir. İkinci hat "Harika" hamle farkını ölçer.
- Motor ayrı bir iş parçacığında (thread) çalışır, arayüz hiç donmaz. Her yeni oyun / PGN bir "nesil" numarası alır,
  eski cevaplar bu numaraya bakılarak çöpe atılır.
- Windows'ta motor `CREATE_NO_WINDOW` ile açılır, böylece siyah konsol penceresi görünmez.

### 2. Stockfish uygulamaya nasıl gömüldü?
- GitHub Actions (`.github/workflows/release.yml`) `v*` etiketi gelince Windows ve Linux sürümlerini oluşturur.
- Resmi Stockfish (`sf_19`, universal x86-64) platforma uygun biçimde indirilip `assets/stockfish.exe` (Windows) veya `assets/stockfish` (Linux) olarak kaydedilir.
- `include_bytes!` motoru derleme sırasında uygulama dosyasının içine koyar. Bu yüzden dosya yaklaşık 100 MB'tır.
- Program açılınca motoru geçici klasöre çıkarır ve oradan başlatır. Linux'ta çıkarılan motor çalıştırılabilir olarak ayarlanır.

### 3. Kazanma olasılığı ve doğruluk
Değerlendirme (centipawn) önce hamleyi yapan oyuncunun bakış açısına çevrilir; mat skorları doğrudan %100 / %0 kabul edilir:

`win_pct(cp) = 100 / (1 + e^(-0.00368208 * cp))`

Hamle kaybı, hamleden önceki ve sonraki oyuncu-kazanma yüzdelerinin farkıdır (en az 0). Hamle doğruluğu:

`move_accuracy = (103.1668 * e^(-0.04354 * win_loss) - 3.1669).clamp(0, 100)`

Her oyuncunun oyun doğruluğu; hamle doğruluklarının harmonik ortalaması ile, kayan penceredeki win% standart
sapmasıyla (ağırlık 0.5–12) ağırlıklandırılmış ortalamanın eşit ağırlıklı ortalamasıdır. Pencere
`max(2, min(8, hamleSayısı / 10))` olarak hesaplanır. Kitap (`Book`) hamleleri %100 sayılır.

### 4. Açılış kitabı
`data/openings/a.tsv`–`e.tsv`, [lichess-org/chess-openings](https://github.com/lichess-org/chess-openings)
CC0 verileridir. `build.rs` SAN satırlarını derleme sırasında FEN'in ilk dört alanına (taş yerleşimi,
hamle sırası, rok hakları ve geçerken alma karesi) göre sıralı, kompakt bir tabloya dönüştürür.
Yarım/tam hamle sayaçları anahtara girmez; tabloyu kullanmak için çalışma zamanında internet gerekmez.
Kitaptaki ara pozisyonlar da tanınır; ilk kitap dışı pozisyonla `Book` etiketi sona erer.

### 5. Hamle sınıflandırması
Eşikler `src/review.rs` içindeki doğrulanan `REVIEW_CONFIG` yapısındadır; kayıp birimi win% puanıdır.
| Sınıf | Koşul |
|---|---|
| En iyi `★` | motorun ilk tercihi veya kayıp ≤ 0,1 |
| Mükemmel `👍` | kayıp ≤ 2 |
| İyi `✓` | kayıp ≤ 5 |
| Hatalı `?!` | kayıp ≤ 10 |
| Yanlış `?` | kayıp ≤ 20 |
| Büyük hata `??` | kayıp > 20 |
| Kaçırma `✗` | rakibin önceki hamlesi yanlış/büyük hata ve bu hamle kazanma fırsatını geri veriyor |
| Harika `!` | en iyi hamle ve ikinci seçenek en az 10 win% puanı geride veya kaybedilen konumu kurtarıyor; geri alışlar ve zorunlu şahlar hariç |
| Muhteşem `!!` | en iyi/mükemmel hamle, SEE'ye göre en az 1 materyal puanlık ve alınabilir fedakârlık, öncesi <%97 ve sonrası >%50 |
| Kitap `📖` | hamle sonrası pozisyon açılış tablosunda |

Kazanma olasılığı <%3 veya >%97 olan konumlarda hata etiketi yumuşatılır. Muhteşem kontrolü yalnızca yasal
alışlar ve statik materyal dengesi (SEE) kullanır; motor dışı taktik taraması yapılmaz.

### 6. Kod yapısı
- **Ortak inceleme mantığı**: iki uygulamadaki `src/review.rs` dosyaları birebir aynıdır; win%, sınıflandırma, doğruluk, SEE ve kitap lookup
- **Satranç matematiği**: (`shakmaty` kütüphanesi kuralları ve hamle üretimini yapar)
- **Ses**: `synth()` sinüs dalgası ve gürültüyle sesleri bellekte üretir, `rodio` çalar
- **Motor thread'i**: UCI konuşması ve analiz
- **Arayüz**: `eframe` / `egui` ile tahta, paneller ve girdi işleme
- **PGN**: `pgn-reader` ile okunur, yalnızca ana hat alınır (varyantlar atlanır)

## Bilinen sınırlamalar
- Taş sembolleri sistem yazı tipine bağlıdır (Windows'ta Segoe UI Symbol).

## Regresyon örnekleri
Snapshot testleri sabit değerlendirme dizileriyle şu sonuçları doğrular (sınıf sırası: Brilliant, Great, Best,
Excellent, Good, Book, Inaccuracy, Miss, Mistake, Blunder); motor sürümünden bağımsızdır:

| PGN | Etiket sayıları | Beyaz doğruluk | Siyah doğruluk |
|---|---|---:|---:|
| `1. e4 e5 2. Nf3 Nc6 3. Bb5` | Book 5 | 100,0% | 100,0% |
| `1. d4 Nf6 2. c4 e6 3. Nc3 Bb4` | Book 6 | 100,0% | 100,0% |
| `1. e4 a6 2. Qh5 h6` | Book 2, Miss 1, Blunder 1 | 49,6% | 29,3% |

## Derleme
Windows derlemesinde `assets/stockfish.exe`, Linux ve macOS derlemelerinde `assets/stockfish` gömülür.
Yerelde platforma uygun dosya yoksa boş bir yer tutucu oluşturulur (o zaman **Özel Stockfish seç...**
ile kendi motorunu göster). `cargo build --release` ile Windows'ta
`target/release/ChessStudio.exe`, Linux'ta `target/release/ChessStudio` oluşur. macOS sürümleri Apple Silicon (`aarch64`) ve Intel (`x86_64`) için ayrı Mach-O ikilileri olarak üretilir. Yeni sürüm için
`v3.9.0` gibi bir etiket gönder:

```
git tag v3.9.0 && git push origin v3.9.0
```

Stockfish GPLv3 lisanslıdır (https://stockfishchess.org).
