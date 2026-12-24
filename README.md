# marina-port

Portu tutan süreci gösterir ve kapatır.

- Dinlenen TCP veya UDP portlarını süreç adı ve PID ile listeler, istenirse tek porta süzer.
- Listeyi ekranda canlı tutar. Ekranda filtrelenebilir ve seçilen süreç onayla kapatılabilir.
- Onay aldıktan sonra portu tutan sürece SIGTERM, istenirse ayrı bir onayla SIGKILL gönderir.

## Çalıştırma

Rust 1.88 veya üstü, `lsof` ve `ps` gerekir. İkisi de macOS ile birlikte gelir. Linux'ta paket yöneticisinden kurulabilir (`lsof` ve `procps`).

```console
$ cargo install --locked --path .

$ marina-port
PORT   PID    PROCESS          ADDRESS
42905  25328  environment-man  127.0.0.1
44723  30247  python3          127.0.0.1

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
| `marina-port kill 3000 --force` | SIGTERM yetmezse yeniden sorar, onay alırsa SIGKILL gönderir |
| `marina-port kill 3000 --yes` | Onay sormadan gönderir. `--force` ile birlikte SIGKILL için de sormaz |

| Seçenek | Ne yapar |
| --- | --- |
| `--udp` | TCP yerine UDP portlarına bakar. Üç komutta da çalışır |
| `--wide` | Kullanıcı adını ve sürecin çalışma klasörünü ekler. `list` ve `watch` ile çalışır |
| `--json` | Listeyi tek bir JSON dizisi olarak yazar. Yalnızca `list` ile çalışır |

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
| 3 | `list` ile sorulan portu tutan bir süreç görünmüyor |

`kill` çıktısını okuyan taraf sinyalden önce kapanırsa sinyal gönderilmez ve kod 1 olur. Sinyalden sonra kapanırsa iş tamamlanır ve kod sonucu gösterir.

### `watch` tuşları

| Tuş | Ne yapar |
| --- | --- |
| Ok tuşları, Page Up, Page Down, Home, End | Satır seçer ve listede gezer |
| `/` | Filtre yazmaya başlatır. Görünen sütunlarda, büyük küçük harf ayırmadan arar. Enter filtreyi tutar, Esc temizler |
| `x` | Seçili süreci kapatmak için sorar. Yalnızca `y` onaylar, başka her tuş vazgeçer |
| `q` veya Esc | Çıkar. Filtre varken Esc önce filtreyi temizler |

Liste ekrana sığmazsa durum satırında hangi satırların göründüğü yazar, örneğin `rows 1-20 of 53`.

## Nasıl çalışır

1. `lsof -nP -w +c 0 -iTCP -sTCP:LISTEN -FpcLfnT` çalıştırılır. UDP için seçim `-iUDP` olur. `--wide` ayrıca `lsof -a -dcwd` ile klasörleri sorar. İki platformda da aynı komutlar kullanılır. macOS'ta her zaman `/usr/sbin/lsof` ve `/bin/ps` çağrılır, Linux'ta ikisi de `PATH` içinde aranır.
2. Bu programlar 5 saniyede bitmezse veya 4 MiB'tan fazla çıktı üretirse kapatılır ve hata verilir.
3. Çıktı `src/lsof/` içinde ayrıştırılır. Beklenmeyen bir satır sessizce atlanmaz, hata olur. Süreç adlarındaki kontrol karakterleri ekrana geçmez.
4. Kapatmadan önce PID 1 (`launchd` veya `init`), programın kendisi ve üst süreçleri (kabuk, terminal gibi) reddedilir. Üst süreçler `ps` ile bulunur, bulunamazsa sinyal gönderilmez.
5. Her sinyalden hemen önce port yeniden taranır. PID ile süreç adı hâlâ aynı portta değilse sinyal gitmez. `watch` ekranındaki kapatma da aynı denetimlerden geçer.
6. Sinyalden sonra portun boşalması 3 saniyeye kadar beklenir. Boşalmazsa portu kimin tuttuğu yazılır.
7. SIGKILL yalnızca daha önce SIGTERM almış ve portu hâlâ tutan sürece gider. Portu bu arada devralan yeni bir sürece gitmez.

`kill` komutunda portu birden fazla süreç tutuyorsa hepsi soruda gösterilir ve onay hepsi için geçerlidir. `watch` yalnızca seçili satırın sürecini kapatır.

## Sınırlar

- **macOS'ta denenmedi.** Geliştirme Linux'ta yapıldı. macOS (Apple Silicon) hedefi için kod `cargo clippy` denetiminden geçti, ama orada bağlanıp çalıştırılmadı.
- **macOS örneği gerçek bir kayıt değil.** `src/lsof/sockets/samples/macos.txt`, Apple'ın yayımladığı lsof 4.91 kaynağındaki biçime göre elle yazıldı. Bir Mac'te yukarıdaki `lsof` komutunun çıktısıyla değiştirilmesi iyi olur. Linux örneği gerçek çıktıdır.
- Başka kullanıcıların süreçleri `sudo` olmadan görünmeyebilir. Bu durumda port boş gibi görünür.
- Kurulmuş bağlantılar gösterilmez. Tek bir karşı uca bağlanmış UDP soketleri de listeye girmez.
- UDP'de dinleme durumu yoktur. Porta bağlı ve herkesten paket kabul eden her soket listelenir.
- Son tarama ile sinyal arasında çok kısa bir aralık kalır. PID bu arada başka bir sürece geçerse bu fark edilmez.
- `launchd` veya benzeri bir yönetici süreci yeniden başlatabilir. Port bu yüzden boşalmazsa yeni süreç bildirilir.
- `watch` ekranı yalnızca SIGTERM gönderir. SIGKILL için `kill --force` gerekir.
- `watch` onaydan hemen sonra kapatılırsa sinyal yine gönderilir, ama sonucu ekranda görünmez.
- `list` veya `kill` dışarıdan bir sinyalle kesilirse, o an takılmış bir `lsof` geride kalabilir. `watch` çıkarken `lsof` sürecini de kapatır.
- `lsof` hatalarını sahte bir `lsof` ile deneyen testler yalnızca Linux'ta çalışır.
