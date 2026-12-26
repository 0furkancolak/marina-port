<img src="assets/logo/logo.svg" alt="marina-port logosu: iskele babasına sarılmış halat" width="120">

# marina-port

[English](README.en.md)

Portu tutan süreci gösterir ve kapatır.

- Dinlenen TCP veya UDP portlarını süreç adı ve PID ile listeler, istenirse porta, sürece veya ağa açık olmaya göre süzer.
- Listeyi ekranda canlı tutar. Ekranda filtrelenebilir ve seçilen süreç onayla kapatılabilir.
- Bağlantıları ve süreç ayrıntılarını gösterir, boş port bulur, bir portun açılmasını bekler.
- Onay aldıktan sonra portu tutan sürece SIGTERM, istenirse ayrı bir onayla SIGKILL gönderir.

## Kurulum

**macOS ve Linux**, [Homebrew](https://brew.sh) ile. Mac paketi Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install 0furkancolak/tap/marina-port
```

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install marina-port
```

Kurulum dosyaları [son sürümün sayfasında](https://github.com/0furkancolak/marina-port/releases/latest): Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`. Windows dosyası imzasız olduğu için ilk açılışta uyarı çıkar.

macOS ve Linux'ta `lsof` ve `ps` gerekir. İkisi de macOS ile birlikte gelir. Linux'ta paket yöneticisinden kurulabilir (`lsof` ve `procps`). Windows'ta başka bir program gerekmez.

**Paketten:** [Releases](https://github.com/0furkancolak/marina-port/releases) sayfasından sisteminize uygun arşivi indirip açabilir, içindeki `marina-port` dosyasını `/usr/local/bin` gibi `PATH` içindeki bir klasöre kopyalayabilirsiniz. Dosyaların özetleri `SHA256SUMS` içindedir. Mac paketi imzalıdır ve Apple onayı vardır. Windows paketi imzasızdır, bu yüzden elle indirilen kopya açılırken Windows uyarı gösterir.

**Kaynaktan:** Rust 1.88 veya üstü gerekir.

```sh
git clone https://github.com/0furkancolak/marina-port
cd marina-port
cargo install --locked --path .
```

## Çalıştırma

```console
$ marina-port
PORT   PID    PROCESS  ADDRESS
43723  32005  python3  127.0.0.1
44723  30247  python3  127.0.0.1

$ marina-port kill 44723
PORT   PID    PROCESS  ADDRESS
44723  30247  python3  127.0.0.1
Send SIGTERM to python3 (PID 30247)? [y/N] y
Sent SIGTERM to python3 (PID 30247).
Port 44723 is free.
```

| Komut | Ne yapar |
| --- | --- |
| `marina-port` veya `marina-port list` | Bütün dinlenen portları listeler |
| `marina-port 3000` veya `marina-port list 3000` | Yalnızca 3000 portunu gösterir |
| `marina-port watch [3000] [--interval 5]` | Listeyi canlı gösterir. Varsayılan aralık 2 saniyedir, `--interval=5` de yazılabilir |
| `marina-port kill 3000` | Onay sorar, sonra SIGTERM gönderir |
| `marina-port kill 3000,8080` | Her port için ayrı denetler ve ayrı sorar. Bir seferde en fazla 20 dolu port kabul eder |
| `marina-port kill 3000 --force` | SIGTERM yetmezse yeniden sorar, onay alırsa SIGKILL gönderir |
| `marina-port kill 3000 --yes` | Onay sormadan gönderir. `--force` ile birlikte SIGKILL için de sormaz |
| `marina-port info 3000` | Sürecin kullanıcısını, klasörünü, çalışma süresini, belleğini ve üst sürecini gösterir |
| `marina-port connections [5432]` | Bağlantıları yerel ve uzak adres, durum ve süreçle listeler. Port iki uçta da aranır |
| `marina-port free [--from 3000]` | Verilen porttan başlayarak ilk boş TCP portunu yazar |
| `marina-port wait 3000 [--until open\|free] [--timeout 60]` | Port açılana veya boşalana kadar bekler. Süre dolarsa kod 1 olur |
| `marina-port open 3000` | Dinlenen portu tarayıcıda `http://localhost:3000` olarak açar. 443 ve 8443 için `https` kullanır |
| `marina-port completions zsh` | bash, zsh veya fish için tamamlama betiği yazar |

`list`, `watch`, `kill`, `info` ve `connections` tek port yerine liste veya aralık da kabul eder: `3000-3010`, `80,443` ya da `80,443,3000-3010`.

| Seçenek | Ne yapar | Çalıştığı komutlar |
| --- | --- | --- |
| `--udp` | TCP yerine UDP portlarına bakar | `list`, `watch`, `kill`, `info`, `connections`, `wait` |
| `--process node` | Adında `node` geçen süreçleri gösterir, büyük küçük harf ayırmaz | `list`, `watch`, `connections` |
| `--exposed` | Yalnızca `127.0.0.1` ve `::1` gibi yerel adresler dışında dinleyenleri gösterir | `list`, `watch` |
| `--wide` | Kullanıcı adını ve sürecin çalışma klasörünü ekler | `list`, `watch` |
| `--notes` | Portta genelde ne çalıştığını (5432 için postgres gibi) ve ağa açık olanları yazar | `list`, `watch` |
| `--group` | Her süreci bütün portlarıyla tek satırda gösterir. `--notes` ile birlikte kullanılamaz | `list` |
| `--json` | Sonucu tek bir JSON dizisi olarak yazar | `list`, `info`, `connections` |

```console
$ marina-port info 34311
Port         TCP 34311
Address      * (exposed to the network)
Process      python3 (PID 12694)
User         root
Directory    /srv/site
Running for  1 s
Memory       13.0 MiB
Parent       bash (PID 12675)
```

```console
$ marina-port 43723 --wide --json
[{"port":43723,"protocol":"tcp","pid":32005,"process":"python3","address":"127.0.0.1","user":"root","directory":"/srv/site"}]
```

Bilinmeyen kullanıcı veya klasör tabloda `-`, JSON'da `null` olur. Komut satırı argümanları gizli değer içerebileceği için hiçbir çıktıda gösterilmez.

### Çıkış kodları

| Kod | Anlamı |
| --- | --- |
| 0 | İş tamamlandı. Port verilmeden alınan boş liste de buna girer |
| 1 | Hata oluştu, onay verilmedi veya port boşalmadı |
| 2 | Argümanlar yanlış |
| 3 | `list`, `info` veya `connections` ile sorulan port, süreç ya da `--exposed` için sonuç bulunamadı |

`kill` çıktısını okuyan taraf sinyalden önce kapanırsa sinyal gönderilmez ve kod 1 olur. Sinyalden sonra kapanırsa iş tamamlanır ve kod sonucu gösterir.

### Kabuk tamamlama

zsh için bu satır `~/.zshrc` dosyasına, `compinit` çağrısından sonra eklenebilir:

```sh
source <(marina-port completions zsh)
```

macOS ile gelen bash 3.2 bu yazımı desteklemez. bash için `eval "$(marina-port completions bash)"` satırı `~/.bashrc` dosyasına eklenebilir. fish için çıktı `~/.config/fish/completions/marina-port.fish` dosyasına yazılabilir. Komutlar, seçenekler ve sabit değerler tamamlanır, port numaraları tamamlanmaz.

### `watch` tuşları

| Tuş | Ne yapar |
| --- | --- |
| Ok tuşları, Page Up, Page Down, Home, End | Satır seçer ve listede gezer |
| `/` | Filtre yazmaya başlatır. Görünen sütunlarda, büyük küçük harf ayırmadan arar. Enter filtreyi tutar, Esc temizler |
| `x` | Seçili süreci kapatmak için sorar. Yalnızca `y` onaylar, başka her tuş vazgeçer |
| `X` | `x` ile kapanmayan sürece SIGKILL göndermek için ayrıca sorar. Başka süreçler için çalışmaz |
| `i` | Seçili sürecin ayrıntı panelini açar ve kapatır |
| `s`, `r` | Sıradaki sütuna göre sıralar, sırayı ters çevirir |
| `u` | TCP ve UDP arasında geçer |
| `q` veya Esc | Çıkar. Filtre varken Esc önce filtreyi temizler |

Yeni açılan port 5 saniye yeşil görünür. Kapanan port listeden hemen çıkar ve 5 saniye durum satırında yazar, örneğin `closed: 3000 node`. Ağa açık adresler sarıdır.

Liste ekrana sığmazsa durum satırında hangi satırların göründüğü yazar, örneğin `rows 1-20 of 53`.

## Windows

- **Windows, penceresi olmayan bir programdan kapanmasını isteyemez. `kill` ve `x`, onaydan sonra süreci hemen sonlandırır; süreç hiçbir şeyi kaydedemez.** Soru `End without saving: node (PID 42)? [y/N]` olarak görünür. `--force` ve `X` burada bir şey değiştirmez.
- Liste doğrudan Windows'tan alınır (`GetExtendedTcpTable`, `GetExtendedUdpTable`). Bütün kullanıcıların portları yönetici yetkisi olmadan görünür. Başka bir kullanıcının sürecini veya bir hizmeti sonlandırmak için yönetici olarak açılmış bir terminal gerekir.
- Windows'un kendisi (PID 4) ve sistemin onsuz çalışamadığı süreçler reddedilir.
- Süreç, son taramadan önce açılıp tutulur. PID bu sırada başka bir sürece geçemez.
- **Olmayanlar:** `connections --udp` (Windows hangi UDP soketinin bağlı olduğunu söylemez, program bunu yazıp kod 1 ile çıkar) ve PowerShell için tamamlama betiği.
- Okuma yetkiniz olmayan süreçlerin kullanıcısı ve klasörü `-` görünür.
- Tek bir karşı uca bağlanmış UDP soketleri de listeye girer.
- Süreci bitmiş ama başka bir sürecin elinde açık kalmış bir portun süreç adı `(ended)` olarak görünür. PID bu arada başka bir sürece geçmişse o süreç gösterilmez, `kill` böyle bir portu reddeder. Süreç başladıktan sonra sistem saati geri alınmışsa süreç yanlışlıkla `(ended)` görünebilir.

## Nasıl çalışır

Bu bölüm macOS ve Linux'u anlatır, farklar [Windows](#windows) başlığındadır.

1. `lsof -nP -w +c 0 -iTCP -sTCP:LISTEN -FpcLfnT` çalıştırılır. UDP için seçim `-iUDP` olur. `--wide` ayrıca `lsof -a -dcwd` ile klasörleri sorar. İki platformda da aynı komutlar kullanılır. macOS'ta her zaman `/usr/sbin/lsof` ve `/bin/ps` çağrılır, Linux'ta ikisi de `PATH` içinde aranır. `connections` aynı komutun `-sTCP:^LISTEN` halini kullanır. Çalışma süresi, bellek ve üst süreç `ps` ile sorulur, `ps` çıktısından da yalnızca süreç adı alınır.
2. Bu programlar 5 saniyede bitmezse veya 4 MiB'tan fazla çıktı üretirse kapatılır ve hata verilir.
3. Çıktı `src/lsof/` içinde ayrıştırılır. Beklenmeyen bir satır sessizce atlanmaz, hata olur. Süreç adlarındaki kontrol karakterleri ekrana geçmez.
4. Kapatmadan önce PID 1 (`launchd` veya `init`), programın kendisi ve üst süreçleri (kabuk, terminal gibi) reddedilir. Üst süreçler `ps` ile bulunur, bulunamazsa sinyal gönderilmez.
5. Her sinyalden hemen önce port yeniden taranır. PID ile süreç adı hâlâ aynı portta değilse sinyal gitmez. `watch` ekranındaki kapatma da aynı denetimlerden geçer.
6. Sinyalden sonra portun boşalması 3 saniyeye kadar beklenir. Boşalmazsa portu kimin tuttuğu yazılır.
7. SIGKILL yalnızca daha önce SIGTERM almış ve portu hâlâ tutan sürece gider. Portu bu arada devralan yeni bir sürece gitmez.

8. `free` ve `wait` önce `lsof` sonucuna bakar. Başka kullanıcıların portları orada görünmeyebileceği için ayrıca yalnızca yerel adrese (`127.0.0.1` ve `::1`) bağlanmayı dener. `free` portu bir an yerel adreste açıp kapatarak da sınar, ağa açmaz.

`kill` komutunda portu birden fazla süreç tutuyorsa hepsi soruda gösterilir ve onay hepsi için geçerlidir. Birden fazla portta bir portun kapanmaması ötekileri durdurmaz, kapanmayanlar sonda yazılır ve kod 1 olur. `watch` yalnızca seçili satırın sürecini kapatır.

## Sınırlar

- **macOS'ta denenenler:** macOS 27.3, Apple M4 üzerinde kaynaktan derlenip denendi. TCP ve UDP listesi ile bağlantılar `lsof` çıktısıyla karşılaştırıldı. `kill` ve `watch` içindeki kapatma, yalnızca deneme için başlatılan süreçlerle sınandı. Program `sudo` ile ve hazır paketten denenmedi. Paketteki Intel sürümü Apple Silicon üzerinde Rosetta ile çalıştırıldı, gerçek bir Intel Mac'te denenmedi.
- **Windows'ta denenenler:** Testler GitHub'ın Windows Server 2022 makinesinde koşar, programı orada elle kullanan olmadı. Liste, `info`, `kill`, konsolda `watch` ve Ctrl+Break sınandı. `open` ile gerçek bir tarayıcı, `watch` sırasında pencerenin kapatılması, renkler ve başka kullanıcıların süreçleri **denenmedi**.
- **`open` ile gerçek bir tarayıcı açılması denenmedi.** Testler Linux'ta sahte bir `xdg-open` kullanıyor.
- **Kabuk tamamlaması:** bash (macOS'taki 3.2 dahil) ve zsh macOS'ta denendi. fish yalnızca Linux'ta denendi. CI yalnızca bash davranışını sınar.
- macOS süreç adlarını 31 karakterde, `info` içindeki üst süreç adını 16 karakterde keser.
- `--exposed` yalnızca dinlenen adrese bakar. Güvenlik duvarı portu yine de kapatıyor olabilir.
- `--notes` port numarasından tahmin eder. Portta gerçekte ne çalıştığını `PROCESS` sütunu gösterir.
- `free` bir portu ayırmaz. Yazdığı port kullanılmadan önce başkası tarafından alınabilir. Yalnızca TCP için çalışır.
- `free` ve `wait`, başka bir kullanıcının yalnızca bir ağ adresinde dinlediği portu `sudo` olmadan fark etmeyebilir. UDP için `wait` yalnızca `lsof` sonucuna bakar.
- macOS ve Linux'ta başka kullanıcıların süreçleri `sudo` olmadan görünmeyebilir. Bu durumda port boş gibi görünür. macOS'ta `launchd` ve bazı VPN programlarının portları böyledir.
- Tek bir karşı uca bağlanmış UDP soketleri `list` çıktısına girmez, `connections --udp` ile görünür.
- UDP'de dinleme durumu yoktur. Porta bağlı ve herkesten paket kabul eden her soket listelenir.
- macOS ve Linux'ta son tarama ile sinyal arasında çok kısa bir aralık kalır. PID bu arada başka bir sürece geçerse bu fark edilmez.
- `launchd` veya benzeri bir yönetici süreci yeniden başlatabilir. Port bu yüzden boşalmazsa yeni süreç bildirilir.
- `watch` içindeki `X`, yalnızca aynı ekranda `x` ile SIGTERM almış son süreç için çalışır.
- `watch` onaydan hemen sonra kapatılırsa sinyal yine gönderilir, ama sonucu ekranda görünmez.
- `list` veya `kill` dışarıdan bir sinyalle kesilirse, o an takılmış bir `lsof` geride kalabilir. `watch` çıkarken `lsof` sürecini de kapatır.
- `lsof` hatalarını sahte bir `lsof` ile deneyen testler yalnızca Linux'ta çalışır.

## Lisans

[Apache-2.0](LICENSE). Kullanılan kütüphanelerin lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır. Sürüm notları [CHANGELOG.md](CHANGELOG.md) dosyasındadır.
