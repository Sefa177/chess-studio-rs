# Chess Studio (Rust) v3.10.5

**Türkçe** | [English](README.en.md)

Stockfish ile oynayabileceğin veya PGN oyunlarını analiz edebileceğin, Windows, Linux ve macOS için satranç uygulaması.
Stockfish motoru yayınlanan uygulama dosyalarının **içine gömülüdür**: ayrıca bir şey kurmana gerek yok.

## İndirme ve kurulum
**[Releases](../../releases)** sekmesinden en son sürümün altındaki, işletim sistemine uygun dosyayı indir. Kurulum yoktur, Stockfish dosyanın içindedir.

| İşletim sistemi | Dosya |
|---|---|
| Windows | `ChessStudio.exe` |
| Linux x86-64 | `ChessStudio` |
| macOS Apple Silicon (M1 ve sonrası) | `ChessStudio-macos-arm64` |
| macOS Intel | `ChessStudio-macos-x64` |

### Windows
1. `ChessStudio.exe` dosyasını indir ve çift tıkla.
2. SmartScreen "Bilgisayarınızı korudu" uyarısı verirse **Ek bilgi → Yine de çalıştır**'a tıkla. Uygulama imzalı olmadığı için bu uyarı normaldir.

### Linux
1. `ChessStudio` dosyasını indir.
2. Terminal'de dosyanın olduğu klasörde çalıştırılabilir yap ve başlat:
   ```
   chmod +x ChessStudio
   ./ChessStudio
   ```
3. Dosya yöneticisinden çift tıklayarak açmak için dosyanın özelliklerinde **Çalıştırılabilir** (Allow executing) seçeneğini aç.
4. Ses için `libasound2` gerekir. Çoğu dağıtımda zaten kuruludur; yoksa `sudo apt install libasound2` (Debian / Ubuntu / Mint).

### macOS
1. Mac'in işlemcisine uygun dosyayı indir (Apple menüsü → **Bu Mac Hakkında**). Apple Silicon için `ChessStudio-macos-arm64`, Intel için `ChessStudio-macos-x64`.
2. Terminal'de dosyanın olduğu klasörde çalıştır (Intel Mac'te dosya adını `ChessStudio-macos-x64` yap):
   ```
   chmod +x ChessStudio-macos-arm64
   ./ChessStudio-macos-arm64
   ```
3. Uygulama imzasız olduğu için Gatekeeper engellerse Finder'da dosyaya Control-tıklayıp **Aç**'ı seç.

## Kullanım
Arayüz İngilizcedir. Sağ paneldeki düğmeler:

**Stockfish'e karşı oynamak**
1. **ELO** kaydırıcısıyla motor gücünü seç (1320-3190).
2. **Play White** veya **Play Black** ile tarafını seç (yeni oyun başlar). Sıfırdan başlamak için **New Game**'e bas.
3. Taşı tıklayıp hedef kareye tıkla ya da sürükle-bırak. Piyon terfisinde açılan pencereden taşı seç.
4. `H` (**Hint**) ile ipucu oku göster, **Undo** ile hamleni geri al, **Flip Board (F)** ile tahtayı çevir, **Resign** ile pes et.
5. Oyun bitince **Review Game** ile oyunu incele, **Download PGN** ile kaydet.

**Bir oyunu analiz etmek**
1. **Load PGN & Analyze…** ile bir `.pgn` dosyası aç ya da **Paste FEN / PGN…** ile metin yapıştırıp **Load**'a bas.
2. **Review depth** ile analiz hızını seç: **Quick** (pozisyon başına 400 bin düğüm) veya **Deep** (2 milyon düğüm). Analiz arka planda ilerler, bitince rozetler ve doğruluk yüzdeleri görünür.
3. Hamleler arasında `Sol` / `Sağ` okları ya da hamle listesiyle gez. Her hamlenin rozeti (`!!`, `!`, `★`, `?!`, `?`, `??`...), motorun en iyi hamlesi (ok) ve Beyaz / Siyah doğruluk yüzdesi gösterilir.
4. **Retry Mistakes** ile hatalarını tekrar çöz, **Play From Here** ile o pozisyondan Stockfish'e karşı devam et.

**Diğer**
- **Copy FEN**: konumun FEN'ini panoya kopyalar.
- **SF vs SF Duel**: iki Stockfish'i farklı ELO'larla birbirine karşı oynatır.
- **Select Custom Stockfish…**: gömülü motor yerine kendi Stockfish dosyanı kullan.
- **Sound: On/Off (M)**: sesi açıp kapatır.

## Özellikler
- **Stockfish'e karşı oyna**: ELO ayarı (1320-3190), Beyaz veya Siyah olarak, tıkla-oyna veya sürükle-bırak, piyon terfi seçimi
- Canlı **değerlendirme çubuğu** (mat tespitiyle), alınan taşlar ve materyal farkı (`+3`)
- İpucu oku, tahtayı çevirme, son hamle ve şah vurgusu
- **FEN kopyala**, **FEN / PGN yapıştır** penceresi
- **Geri al**, incelemede **buradan oyna** ve **hataları tekrar çöz**
- Üç kez tekrar ve 50 hamle kuralıyla beraberlik
- **PGN inceleme**: Stockfish MultiPV 2 (sabit düğüm bütçesi: hızlı 400 bin, derin 2 milyon) ve chess.com tarzı hamle sınıflandırması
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
- İncelemede `MultiPV 2` ile en iyi iki hat alınır; her pozisyon sabit düğüm bütçesiyle (hızlı 400 bin, derin 2 milyon) aranır; sonuç işlemci hızına bağlı değildir. İkinci hat "Harika" hamle farkını ölçer.
- Motor ayrı bir iş parçacığında (thread) çalışır, arayüz hiç donmaz. Her yeni oyun / PGN bir "nesil" numarası alır,
  eski cevaplar bu numaraya bakılarak çöpe atılır.
- Windows'ta motor `CREATE_NO_WINDOW` ile açılır, böylece siyah konsol penceresi görünmez.

### 2. Stockfish uygulamaya nasıl gömüldü?
- GitHub Actions (`.github/workflows/release.yml`) `v*` etiketi gelince Windows, Linux ve macOS sürümlerini oluşturur.
- Resmi Stockfish (`sf_19`, universal x86-64) platforma uygun biçimde indirilip `assets/stockfish.exe` (Windows) veya `assets/stockfish` (Linux) olarak kaydedilir.
- `include_bytes!` motoru derleme sırasında uygulama dosyasının içine koyar. Bu yüzden dosya yaklaşık 100 MB'tır.
- Program açılınca motoru geçici klasöre çıkarır ve oradan başlatır. Linux'ta çıkarılan motor çalıştırılabilir olarak ayarlanır.

### 3. Kazanma olasılığı ve doğruluk
Değerlendirme (centipawn) önce hamleyi yapan oyuncunun bakış açısına çevrilir; centipawn ±1000 ile sınırlanır (%97,5), mat skorları doğrudan %100 / %0 kabul edilir:

`win_pct(cp) = 100 / (1 + e^(-0.00368208 * cp))`

Hamle kaybı, hamleden önceki ve sonraki oyuncu-kazanma yüzdelerinin farkıdır (en az 0). Hamle doğruluğu, yayımlanmış eski Chess.com CAPS eğrisini kullanır; güncel CAPS2 formülü açık değildir:

`move_accuracy = (103.1668 * e^(-0.04354 * win_loss) - 3.1669).clamp(0, 100)`

Her oyuncunun oyun doğruluğu (Lichess formülü); hamle doğruluklarının harmonik ortalaması ile, tüm oyunun win% dizisindeki kayan pencerenin standart
sapmasıyla (ağırlık 0.5–12) ağırlıklandırılmış ortalamanın eşit ağırlıklı ortalamasıdır. Pencere
`max(2, min(8, hamleSayısı / 10))` olarak hesaplanır. Kitap (`Book`) hamleleri %100 sayılır.

### 4. Açılış kitabı
`data/openings/a.tsv`–`e.tsv`, [lichess-org/chess-openings](https://github.com/lichess-org/chess-openings)
CC0 verileridir. `build.rs` SAN satırlarını derleme sırasında FEN'in ilk dört alanına (taş yerleşimi,
hamle sırası, rok hakları ve geçerken alma karesi) göre sıralı, kompakt bir tabloya dönüştürür.
Yarım/tam hamle sayaçları anahtara girmez; tabloyu kullanmak için çalışma zamanında internet gerekmez.
Kitaptaki ara pozisyonlar da tanınır; ilk kitap dışı pozisyonla `Book` etiketi sona erer.

### 5. Hamle sınıflandırması
Hamle etiketleri, motor kazanma olasılığı kaybı ve taktik bağlamı kullanır; Chess.com güncel CAPS2 sınıflandırma eşiklerini yayımlamamıştır.
Eşikler `src/review.rs` içindeki doğrulanan `REVIEW_CONFIG` yapısındadır; kayıp birimi win% puanıdır.
| Sınıf | Koşul |
|---|---|
| En iyi `★` | motorun ilk tercihi veya kayıp ≤ 0,1 |
| Mükemmel `👍` | kayıp ≤ 2 |
| İyi `✓` | kayıp ≤ 5 |
| Hatalı `?!` | kayıp ≤ 10 |
| Yanlış `?` | kayıp ≤ 20 |
| Büyük hata `??` | kayıp > 20 |
| Kurnaz `!?` | "İyi" veya "Hatalı" hamle; taş fedası, çatal veya mat tehdidi kurar, motorun en iyi hamlesi aynı türde tehdit değildir. Geri çekilme, terfi ve geri alma sayılmaz |
| Kaçırma `✗` | rakibin önceki hamlesi yanlış/büyük hata ve bu hamle kazanma fırsatını geri veriyor |
| Harika `!` | en iyi hamle ve ikinci seçenek en az 10 win% puanı geride veya kaybedilen konumu kurtarıyor; geri alışlar ve zorunlu şahlar hariç |
| Muhteşem `!!` | en iyi/mükemmel hamle (kayıp ≤ 2), gerçek **taş** fedası (SEE'ye göre yeni sunulan ≥ 2 net puan; piyon alışı, geri alma, şahtan kaçma, terfi ve şah hamlesi sayılmaz), alternatif hamle <%90 (zaten kazanılmış değil), sonrası ≥%40 |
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

## Derleme
Windows derlemesinde `assets/stockfish.exe`, Linux ve macOS derlemelerinde `assets/stockfish` gömülür.
Yerelde platforma uygun dosya yoksa boş bir yer tutucu oluşturulur (o zaman **Özel Stockfish seç...**
ile kendi motorunu göster). `cargo build --release` ile Windows'ta
`target/release/ChessStudio.exe`, Linux'ta `target/release/ChessStudio` oluşur. macOS sürümleri Apple Silicon (`aarch64`) ve Intel (`x86_64`) için ayrı Mach-O ikilileri olarak üretilir. Yeni sürüm için
`v3.10.5` gibi bir etiket gönder (önce `Cargo.toml`'daki sürümü de güncelle):

```
git tag v3.10.5 && git push origin v3.10.5
```

Stockfish GPLv3 lisanslıdır (https://stockfishchess.org).
