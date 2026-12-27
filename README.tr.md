<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Marina Port logosu">

<h1>Marina Port</h1>

Bir TCP veya UDP portunu hangi sürecin tuttuğunu gösterir, onayınızla o süreci kapatır.

[Web sitesi](https://marina-port.nafru.com/) | [İndirme](https://github.com/0furkancolak/marina-port/releases/latest) | [Destek](https://github.com/sponsors/nafrucom)

[English](README.md) | Türkçe | [Deutsch](README.de.md)

[![Sürüm](https://img.shields.io/github/v/release/0furkancolak/marina-port)](https://github.com/0furkancolak/marina-port/releases/latest)
[![CI](https://github.com/0furkancolak/marina-port/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/marina-port/actions/workflows/ci.yml)
[![Lisans: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

<img src="docs/ekran.png" alt="Marina Port'un terminaldeki canlı listesi: süreç numarası, süreç adı ve adresle beş dinlenen port, ilk satır seçili, son satırda tuşlar.">

## Hangi sorunu çözer

Geliştirme sunucusunu açarsınız ve "Address already in use" yazar. Belki dün kapanmayan bir süreçtir, belki başka bir projenin veritabanı. Sonra `lsof` seçeneklerini hatırlamaya çalışır, çıktıdan bir PID seçer ve doğru süreç olmasını umarak `kill` yazarsınız.

Marina Port bu üç adımı tek komuta indirir. Programı adıyla gösterir, kapatmadan önce sorar ve sinyalden hemen önce portun hâlâ aynı süreçte olduğunu denetler.

## Özellikler

- **Portu kimin tuttuğu.** TCP ve UDP için port, PID, süreç adı ve adres tek tabloda görünür.
- **Sorarak kapatma.** Onayınızdan sonra SIGTERM gönderir. SIGKILL yalnızca `--force` ve ikinci bir onayla gider.
- **Yanlışa karşı koruma.** PID 1, Marina Port'un kendisi ve üst süreçleri her zaman reddedilir.
- **Canlı liste.** `watch` ekranında süzebilir, sıralayabilir, ayrıntılara bakabilir ve süreç kapatabilirsiniz.
- **Başkalarının ulaşabildikleri.** `--exposed` yalnızca kendi bilgisayarınızın dışını da dinleyen portları gösterir.
- **Betikler için komutlar.** `free` boş port bulur, `wait` portun açılmasını veya boşalmasını bekler, `--json` veri yazar.
- **Ayrıntılar ve bağlantılar.** `info` kullanıcıyı, klasörü, belleği ve üst süreci, `connections` kimin bağlı olduğunu gösterir.
- **Ekranda gizli değer yok.** Süreçlerin komut satırı argümanları parola içerebileceği için hiç gösterilmez.

## Kurulum

**macOS ve Linux** için [Homebrew](https://brew.sh) kullanılabilir. Mac paketi Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install 0furkancolak/tap/marina-port
```

**Windows** (x86_64) için [Scoop](https://scoop.sh) kullanılabilir:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install marina-port
```

**Kurulum dosyaları** [son sürümün sayfasındadır](https://github.com/0furkancolak/marina-port/releases/latest): Windows için `setup.exe`, Debian ve Ubuntu için `.deb` (x86_64). Diğer Linux dağıtımları için `.tar.gz` ve `SHA256SUMS` da aynı sayfadadır. Mac paketi imzalıdır ve Apple onaylıdır. Windows dosyaları imzasızdır, bu yüzden elle indirdiğiniz kopyayı açarken Windows uyarı gösterir.

**Kaynaktan** kurmak için Rust 1.88 veya üstü gerekir:

```sh
git clone https://github.com/0furkancolak/marina-port
cd marina-port
cargo install --path . --locked
```

macOS ve Linux'ta `lsof` ve `ps` gerekir. İkisi de macOS ile birlikte gelir. Linux'ta `lsof` ve `procps` paketlerindedir. Windows'ta başka bir şey gerekmez.

## Hızlı başlangıç

```sh
marina-port                          # dinlenen TCP portlarını listeler
marina-port kill 3000                # sorar, sonra 3000 portundaki süreci kapatır
marina-port watch                    # canlı liste, q çıkar
marina-port --exposed --notes        # başka makinelerin ulaşabileceği portlar
marina-port free --from 3000         # ilk boş port
marina-port wait 3000 --timeout 30   # port açılana kadar bekler
```

Bir süreci kapatmak şöyle görünür:

```console
$ marina-port kill 44723
PORT   PID    PROCESS  ADDRESS
44723  30247  python3  127.0.0.1
Send SIGTERM to python3 (PID 30247)? [y/N] y
Sent SIGTERM to python3 (PID 30247).
Port 44723 is free.
```

`marina-port 80,443,3000-3010` gibi liste veya aralık da yazılabilir. `watch` ekranında `/` süzer, `x` seçili süreci sorarak kapatır, `i` ayrıntılarını gösterir.

## Sınırlar

- **Windows'ta `kill` ve `x`, onayınızdan sonra süreci hemen sonlandırır ve süreç hiçbir şeyi kaydedemez.** Windows, penceresi olmayan bir programdan kapanmasını isteyemez.
- `--yes` sormadan kapatır. `--force` ile birlikte SIGKILL için de sormaz.
- macOS ve Linux'ta başka kullanıcıların süreçleri `sudo` olmadan görünmeyebilir, portları da boş gibi görünür.
- `--exposed` yalnızca adrese bakar. Güvenlik duvarı portu yine de kapatıyor olabilir.
- macOS ve Linux'ta son denetim ile sinyal arasında çok kısa bir aralık kalır.
- Windows'ta testler GitHub'ın Windows Server 2022 makinesinde koşar, orada elle kullanan olmadı. `connections --udp` ve PowerShell tamamlaması orada yoktur.
- macOS'ta Apple M4 ve macOS 27.3 ile denendi. Mac paketinin Intel bölümü yalnızca Rosetta ile açılıp sürümüne bakılarak denendi, gerçek bir Intel Mac'te kullanılmadı. `sudo` ile çalıştırma ve `open` ile gerçek bir tarayıcı açma denenmedi.

[Listenin tamamı](docs/usage.tr.md#sınırlar) ayrıntılı başvurudadır.

## Belgeler

- [Ayrıntılı başvuru](docs/usage.tr.md): bütün seçenekler ve tuşlar, nasıl çalıştığı, nasıl denendiği, sınırların tamamı
- [Değişiklikler](CHANGELOG.md)
- `marina-port --help` seçenekleri terminalde gösterir (İngilizce)

## Katkı

Hataları ve önerilerinizi [issue](https://github.com/0furkancolak/marina-port/issues) olarak yazabilirsiniz. Pull request göndermeden önce testler `cargo test --locked` ile çalıştırılabilir. Güvenlik sorunları herkese açık yazılmadan, [SECURITY.md](SECURITY.md) dosyasında anlatıldığı gibi özel olarak bildirilebilir. Diğer konular için [Nafru iletişim sayfası](https://nafru.com/tr/iletisim) kullanılabilir.

## Destek

Marina Port size zaman kazandırıyorsa geliştirilmesine [GitHub Sponsors](https://github.com/sponsors/nafrucom) üzerinden destek olabilirsiniz. Destek olsanız da olmasanız da bütün özellikler ücretsiz kalır.

## Lisans

[Apache-2.0](LICENSE). Üçüncü taraf yazılımların lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır. [Nafru](https://nafru.com/tr) tarafından geliştirilir.
