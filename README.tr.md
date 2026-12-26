<p align="center"><img src="assets/icon.png" width="96" alt=""></p>
<h1 align="center">DimDial</h1>
<p align="center">Windows için küçücük bir ekran parlaklığı ve karartma programı.<br><a href="README.md">English</a></p>

<p align="center"><img src="assets/panel.tr.png" width="360" alt="Panel: monitör başına bir kaydırıcı. Sağ taraf monitörün gerçek ışığı, sol taraf ek karartma."></p>

Monitör başına tek kaydırıcıyla iki iş yapar:

- **Gerçek parlaklık:** Monitörün kendi ışığını DDC/CI ile ayarlar.
- **Sıfırın altı:** Işık zaten 0'daysa aynı kaydırıcı devam eder, görüntüyü tıklamaları geçiren siyah bir katmanla %90'a kadar karartır.

DDC/CI'ya cevap vermeyen monitör de sadece katmanla ayarlanır.

## Özellikler

- Takılı bütün monitörleri kendisi bulur, aynı modelden birkaç tane olsa da. Takıp çıkarmayı çalışırken fark eder.
- `Ctrl+Win+↑` / `Ctrl+Win+↓` bütün ekranları ayarlar, `Ctrl+Win+Home` karartmayı kapatıp açar.
- Karartma ekran görüntülerine çıkmaz.
- İsteğe bağlı: tam ekran oyun ve filmde karartmayı kapatma, Windows'la başlatma.
- Monitöre her adımda değil, kaydırıcıyı bırakınca yazar.
- İnternete bağlanan kod, kurulum ve yönetici izni yok. Ayarlar programın yanındaki küçük bir metin dosyasında durur.

## İndirme

1. Zip dosyasını [Releases](https://github.com/aliieroglu/dimdial/releases) sayfasından indirip aç.
2. `DimDial.exe`'yi çalıştır. Güneş simgesi saatin yanında, belki `^` okunun içinde çıkar.

Başlat menüsüne eklemek için açtığın klasörde:

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

Program imzalı değil, Windows ilk açılışta uyarabilir. İstersen kaynak kodu okuyup kendin derleyebilirsin.

64 bit Windows 10 (2004 ve sonrası) ya da Windows 11 gerekir. Arayüz Türkçe ve İngilizcedir; Windows'un diline uyar, sağ tık menüsünden değişir.

## Twinkle Tray ile karşılaştırma

[Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray) bu işin bilinen açık kaynaklı programı ve çok daha fazlasını yapıyor. DimDial, çok küçük olan ve monitörün en düşük ayarından da karanlığa inebilen bir şey istediğim için var.

| | DimDial 0.1.0 | Twinkle Tray 1.17.2 |
|---|---|---|
| Altyapı | Rust, doğrudan Windows API | Electron |
| İşlem sayısı | 1 | 5 |
| Bellek (private bytes) | **2,2 MB** | 281,6 MB |
| Diskteki boyut | **0,4 MB** | 297 MB |
| DDC/CI ile gerçek ışık | Var | Var |
| 0'ın altına karartma | Var | Bulamadım |
| DDC/CI'sız monitör | Karartma katmanı | Ayarlanamadı¹ |
| Dizüstünün kendi ekranı | Sadece karartma katmanı | Gerçek parlaklık |
| Kontrast, HDR/SDR parlaklığı, güç | Yok | Var |
| Saate ve boşta kalmaya göre ayar | Yok | Var |
| Monitöre özel kısayol, eşitleme | Yok | Var |
| Dil | Türkçe, İngilizce | Çok sayıda |
| Kullanım verisi | Yok | Varsayılan açık, kapatılabilir² |
| Geçmişi | Yeni, tek bilgisayarda denendi | Yıllardır kullanılıyor, binlerce kullanıcı |

Zamanlama, kontrast, dizüstü parlaklığı ya da tema istiyorsan **Twinkle Tray**. Sadece kaydırıcı istiyorsan, belleği önemsiyorsan ya da 0'dan da karanlığa inmen gerekiyorsa **DimDial**.

<details>
<summary>Nasıl ölçüldü?</summary>

Tek bir Windows 11 bilgisayar, iki monitör, Aralık 2026, iki program da boşta. Bellek, programın bütün işlemlerinin "private bytes" toplamı (PowerShell'de `PrivateMemorySize64`). Görev Yöneticisi farklı sayar ve ikisi için de daha düşük gösterir. Sende sayılar farklı çıkabilir.

¹ Denenen bilgisayarda DDC/CI'ya cevap vermeyen bir Philips 222E ayarlanamadı.
² 1.17.2'nin kaynak koduna göre ayar açıkken yaklaşık 29 dakikada bir Google Analytics'e program sürümü, Windows sürümü ve rastgele bir kimlik gider. Ayarlar sayfası bunu yazıyor ve kişisel bilgi gönderilmediğini söylüyor.

</details>

## Bilinen sınırlar

- Başlat menüsü gibi bazı Windows pencereleri katmanın üstünde parlak kalabilir.
- Exclusive tam ekran oyunlar kararmayabilir. Diğer oyunlarda katman gecikmeyi ya da değişken yenileme hızını etkileyebilir; sağ tık menüsündeki tam ekran seçeneğini kullan.
- Fare imleci kararmayabilir.
- VGA/DVI dönüştürücüler, dock'lar ve bazı monitörler DDC/CI geçirmez. Birçok monitörün kendi menüsünde DDC/CI ayarı vardır.

## Derleme

MSVC araçlı [Rust](https://rustup.rs) ve Windows SDK gerekir.

```powershell
cargo build --release
cargo test
```

`install.ps1`, `target\release` içindeki derlemeyi de kurar.

## Lisans

[MIT](LICENSE). Twinkle Tray ile bir bağı yoktur.
