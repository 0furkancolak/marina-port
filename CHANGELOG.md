# Değişiklikler

## 0.2.0

- Lisans MIT yerine Apache-2.0
- Windows için kurulum programı, Debian ve Ubuntu için `.deb` paketi
- Mac paketi Intel işlemcili Mac'lerde de çalışır.
- Windows (x86_64) paketi. Portlar ve süreçler doğrudan Windows'tan okunur. Windows'ta sinyal olmadığı için `kill` süreci onaydan sonra hemen sonlandırır. `connections --udp` orada yoktur.
- Homebrew ve Scoop ile kurulum.

## 0.1.0

İlk sürüm.

- `list`: dinlenen TCP ve UDP portları; port listesi, aralık, süreç adı ve ağa açık olma süzgeçleri; tablo ve JSON çıktısı.
- `watch`: canlı liste, filtre, sıralama, ayrıntı paneli, TCP ile UDP geçişi, onaylı SIGTERM ve SIGKILL.
- `kill`: bir veya birden çok portu tutan süreçleri onayla kapatma, `--force` ile ikinci onaydan sonra SIGKILL.
- `info`, `connections`, `free`, `wait` ve `open` komutları.
- bash, zsh ve fish için tamamlama betikleri.

macOS 27.3, Apple M4 üzerinde denendi. Denenmeyenler README'de "Sınırlar" başlığındadır.
