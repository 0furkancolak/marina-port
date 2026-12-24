# marina-port

Portu tutan süreci gösterir ve kapatır.

- Dinlenen TCP portlarını süreç adı ve PID ile listeler, istenirse tek porta süzer.
- Listeyi ekranda canlı tutar.
- Onay aldıktan sonra portu tutan sürece SIGTERM gönderir.

## Çalıştırma

Rust 1.88 veya üstü ve `lsof` gerekir. `lsof` macOS ile birlikte gelir. Linux'ta paket yöneticisinden kurulabilir.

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
| `marina-port watch [3000] [--interval 5]` | Listeyi canlı gösterir. Varsayılan aralık 2 saniyedir, `--interval=5` de yazılabilir. Ok tuşları, Page Up, Page Down, Home ve End ile gezilir, `q` ile çıkılır |
| `marina-port kill 3000` | Onay sorar, sonra SIGTERM gönderir |
| `marina-port kill 3000 --yes` | Onay sormadan gönderir |

Çıkış kodu başarıda 0, hatada veya onay verilmediğinde 1, yanlış argümanda 2'dir. Boş liste hata sayılmaz. `kill` çıktısını okuyan taraf sinyalden önce kapanırsa sinyal gönderilmez ve kod 1 olur. Sinyalden sonra kapanırsa iş tamamlanır ve kod sonucu gösterir.

## Nasıl çalışır

1. `lsof -nP -w +c 0 -iTCP -sTCP:LISTEN -FpcfnT` çalıştırılır. İki platformda da aynı komut kullanılır. macOS'ta her zaman `/usr/sbin/lsof` çağrılır, Linux'ta `lsof` `PATH` içinde aranır.
2. `lsof` 5 saniyede bitmezse veya 4 MiB'tan fazla çıktı üretirse kapatılır ve hata verilir.
3. Çıktı `src/lsof/parser.rs` içinde ayrıştırılır. Beklenmeyen bir satır sessizce atlanmaz, hata olur. Süreç adlarındaki kontrol karakterleri ekrana geçmez.
4. `kill`, her sürece sinyal göndermeden hemen önce portu yeniden tarar. PID ile süreç adı hâlâ aynı portta değilse sinyal gitmez.
5. Sinyalden sonra portun boşalması 3 saniyeye kadar beklenir. Boşalmazsa portu kimin tuttuğu yazılır.

Portu birden fazla süreç tutuyorsa hepsi soruda gösterilir ve onay hepsi için geçerlidir. PID 1 (`launchd` veya `init`) hiçbir zaman hedef olmaz.

`watch` listesi ekrana sığmazsa durum satırında hangi satırların göründüğü yazar, örneğin `rows 1-20 of 53`.

## Sınırlar

- **macOS'ta denenmedi.** Geliştirme Linux'ta yapıldı. macOS (Apple Silicon) hedefi için kod `cargo clippy` denetiminden geçti, ama orada bağlanıp çalıştırılmadı.
- **macOS örneği gerçek bir kayıt değil.** `src/lsof/parser/samples/macos.txt`, Apple'ın yayımladığı lsof 4.91 kaynağındaki biçime göre elle yazıldı. Bir Mac'te yukarıdaki `lsof` komutunun çıktısıyla değiştirilmesi iyi olur. Linux örneği gerçek çıktıdır.
- Başka kullanıcıların süreçleri `sudo` olmadan görünmeyebilir. Bu durumda port boş gibi görünür.
- Yalnızca dinlenen TCP portları gösterilir. UDP ve kurulmuş bağlantılar yoktur.
- Yalnızca SIGTERM gönderilir. Bunu yok sayan süreç bildirilir, SIGKILL ile zorlanmaz.
- Son tarama ile sinyal arasında çok kısa bir aralık kalır. PID bu arada başka bir sürece geçerse bu fark edilmez.
- `launchd` veya benzeri bir yönetici süreci yeniden başlatabilir. Port bu yüzden boşalmazsa yeni süreç bildirilir.
- `watch` yalnızca gösterir, ekrandan süreç kapatılmaz.
- `list` veya `kill` dışarıdan bir sinyalle kesilirse, o an takılmış bir `lsof` geride kalabilir. `watch` çıkarken `lsof` sürecini de kapatır.
- `lsof` hatalarını sahte bir `lsof` ile deneyen testler yalnızca Linux'ta çalışır.
