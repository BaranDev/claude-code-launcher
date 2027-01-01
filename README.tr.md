<img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/logo.webp" width="96" alt="Claude Launcher logosu, göz kırpan kedi şeklinde bir konuşma balonu">

# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml) [![npm](https://img.shields.io/npm/v/@barandev/claude-launcher)](https://www.npmjs.com/package/@barandev/claude-launcher) [![license](https://img.shields.io/badge/license-MIT%20%2B%20Attribution-blue)](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE) [![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/BaranDev/claude-code-launcher/badge)](https://scorecard.dev/viewer/?uri=github.com/BaranDev/claude-code-launcher)

<p align="center"><a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.md">English</a> · <b>Türkçe</b> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.zh-CN.md">简体中文</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ja.md">日本語</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ko.md">한국어</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.es.md">Español</a></p>

<p align="center"><a href="#neler-var">Neler var</a> · <a href="#temalar">Temalar</a> · <a href="#kurulum">Kurulum</a> · <a href="#güvenlik">Güvenlik</a> · <a href="#yardım">Yardım</a> · <a href="#lisans">Lisans</a></p>

**Bütün Claude Code sohbetlerin tek listede. Birini seç, saniyeler içinde doğru klasörde kaldığın yerdesin.**

Resmi olmayan bir topluluk aracı. Anthropic ile bağlantısı yok ve Anthropic tarafından desteklenmiyor.

[Claude Code](https://docs.anthropic.com/en/docs/claude-code) 30 gün açmadığın sohbetleri sana haber vermeden siler. Kalanlar da bugüne kadar çalıştığın klasörlere dağılır. Bu launcher bütün projelerindeki sohbetleri tek listede toplar, seçtiğini kendi klasöründe açar ve biri silinmeden önce seni uyarır.

```bash
npm i -g @barandev/claude-launcher
ccl
```

<sub>Sadece denemek istersen `npx @barandev/claude-launcher`</sub>

<video src="https://github.com/user-attachments/assets/67bc397b-bcb6-46b7-9049-2a243382e384" controls>
  <a href="https://github.com/BaranDev/claude-code-launcher"><img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/preview.png" alt="Bütün projelerdeki Claude sohbetleri tek listede"></a>
</video>

İlk kez mi kullanıyorsun? [Eğitim videolarını izle](https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md). Temelleri bir dakikada öğrenirsin, her özelliğin de kısa bir videosu var. Uygulama ve rehberler şimdilik İngilizce.

## Neler var

- **Bütün sohbetler tek listede.** Adından ya da yazdığın bir şeyden bulursun, lazım olanlara yıldız koyar, gerisini gruplarsın
- **Sohbetlerin kaybolmaz.** Claude Code'un silmek üzere olduklarını görür, tek tuşla hepsini saklarsın. Sildiğin sohbetler 30 gün boyunca geri gelebilir
- **Tek pencerede birçok sohbet.** Sekmelerde ya da yan yana çalışmaya devam ederler, biri seni beklediğinde ekranda haber çıkar
- **Aynı sohbetler tek tuşla geri gelir.** Açık sekmelerini bir adla kaydedersin, Enter hepsini aynı sırayla açar
- **Geri alma.** Bir klasörde açarsın, sonra dosyalarını istediğin mesajdan önceki haline döndürürsün. Dosyayı bir shell komutu değiştirmiş olsa da çalışır
- **Limitlerin en üstte.** 5 saatlik ve 7 günlük limitlerini ve ne zaman sıfırlanacaklarını görürsün
- **Başka bilgisayara taşıma.** Sohbetler, skill'ler ve ayarlar tek dosyaya sığar, giriş bilgilerin dosyaya girmez
- **İş ve ev hesapları ayrı.** Her birinin kendi girişi ve ayarları olur. Sohbetlerin hepsinde görünür
- **Her sohbetin arkasında pixelart.** Beş tema hazır gelir, istersen kendi temanı yaparsın

Her özellik, tuş, komut ve ayar [GUIDE.md](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md) içinde anlatılıyor.

## Temalar

Ctrl+O menüsünde temalar arasında geçiş yapabilir, kendi temanı kurabilir ya da kısa bir sohbette Claude'a yaptırabilirsin. Nasıl yapıldığı [SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md) içinde.

| Synthwave | Voyage |
| --- | --- |
| ![Synthwave teması](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/synthwave-picker.webp) | ![Voyage teması](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/voyage-picker.webp) |
| Karanlık bir şehrin üstünde neon gün batımı, ilk açılışta gelen tema | Lacivert ve altın renklerinde gece denizi |

| Bubblegum Light | Bubblegum Dark |
| --- | --- |
| ![Bubblegum Light teması](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-picker.webp) | ![Bubblegum Dark teması](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-dark-picker.webp) |
| Gündüz vakti şeker krallığı, pastel pembe ve neşeli | Aynı krallığın gecesi, sakin ve göz yormuyor |

| Medieval |
| --- |
| ![Medieval teması](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/medieval-picker.webp) |
| Alacakaranlıkta bir kale, şövalyeleri ve bir ejderha |

## Kurulum

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher&amp;time=night">
  <img src="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher" width="100%" alt="Büyük bir ayın önünde, gagasında mektup tutan bir kuzgun, pixelart">
</picture>
</a>
</p>

Kalıcı olması için npm ile kurabilirsin. Kısa `ccl` komutu da uzun `claude-launcher` komutu da birlikte gelir.

```bash
npm i -g @barandev/claude-launcher
ccl
```

Node.js yok mu? Zaten kullandığın bir paket yöneticisi de olur.

| Paket yöneticisi | Sistem | Komut |
| --- | --- | --- |
| Homebrew | macOS, Linux | `brew install barandev/tap/claude-code-launcher` |
| Scoop | Windows | Önce `scoop bucket add barandev https://github.com/BaranDev/homebrew-tap`, sonra `scoop install barandev/claude-code-launcher` |
| Chocolatey | Windows, yönetici olarak | `choco install claude-code-launcher` |
| Cargo | Rust kurulu her sistem | `cargo install claude-code-launcher` |
| winget | Windows | Yakında |

Bunlarla `claude-launcher` komutu kurulur, `ccl` komutunu da karşılama ekranından ekleyebilirsin. İkisi aynı işi yapar.

Tek satırlık komut da var. Hazır programı indirir ve kurmadan önce SHA256 değerini kontrol eder.

```powershell
irm https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.sh | sh
```

Windows x64, Linux x64, macOS arm64 ve macOS x64 üzerinde çalışır. Claude Code 2.1.335 ya da daha yenisi gerekir. En güzel görüntüyü Windows Terminal, kitty, WezTerm, iTerm2 ve GNOME Terminal gibi truecolor destekleyen terminallerde alırsın. [Kurulumun ayrıntıları](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#install)

### Güncelleme

`ccl update` en yeni sürümü, launcher'ı hangi yolla kurduysan o yolla kurar. Paket yöneticisi ya da `cargo install` kullandıysan çalıştıracağın komutu gösterir. [Güncellemenin ayrıntıları](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#update)

### Kaldırma

Önce `ccl uninstall` komutunu çalıştırman, sonra paketi kurduğun yolla kaldırman yeterli. npm için bu komut `npm rm -g @barandev/claude-launcher`. Sohbetlerin yerinde kalır. [Neleri kaldırdığı](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#uninstall)

## Güvenlik

- **Telemetri yok.** Kullanım verisi toplamaz, çökme raporu göndermez, seni takip etmez
- **Giriş bilgilerine dokunmaz.** Launcher onları okumaz, kopyalamaz ve saklamaz
- **İnterneti az kullanır.** Kendi başına sadece yeni sürüm var mı diye bakar, onu da en fazla 3 saatte bir yapar. Limitlerini Anthropic'e Claude Code sorar. İkisini de kapatabilirsin
- **Sohbetlerin bilgisayarında kalır.** Yazdıkların ve sohbet adların log dosyasına girmez
- **Sürümleri kendin kontrol edebilirsin.** GitHub Actions herkese açık koddan derler, her sürüm checksum ve imzalı derleme kaydıyla gelir

Okuduğu, yazdığı ve gönderdiği her şey [rehberde](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#safe-by-design) tek tek yazıyor.

## Yardım

Ctrl+O menüsündeki **Report a bug or ask for a feature** seçeneği, ayrıntıları senin yerine doldurulmuş bir GitHub formu açar. Türkçe de yazabilirsin. Kodu değiştirmek istersen [CONTRIBUTING.md](https://github.com/BaranDev/claude-code-launcher/blob/main/CONTRIBUTING.md) dosyasına, güvenlik açığı bulduysan [SECURITY.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SECURITY.md) dosyasına bakabilirsin.

## Lisans

[Atıf şartlı MIT](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE). Özgürce kullanabilir, değiştirebilir ve paylaşabilirsin. Tek kural, barandev imzasının uygulamada görünür kalması. Yapan [Barandev](https://github.com/BaranDev).

Claude ve Claude Code, Anthropic'in ticari markalarıdır.

Pixel GitHub simgesi GitHub'ın kendi favicon'undan alındı. GitHub ve GitHub logosu, GitHub, Inc. şirketinin ticari markalarıdır.

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/forest-footer?time=night">
  <img src="https://questlog.cc/decorations/forest-footer" width="100%" alt="Akşam vakti bir orman, uyuyan bir tilki ve bir kedi, pixelart">
</picture>
</a>
</p>

<sub><a href="https://questlog.cc">Pixelart görseller Questlog'dan, onu da ben yaptım!</a></sub>
