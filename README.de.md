<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Marina Port Logo">

<h1>Marina Port</h1>

Zeigt, welcher Prozess einen TCP- oder UDP-Port belegt, und beendet ihn nach Ihrer Bestätigung.

[Website](https://marina-port.nafru.com/en/) | [Download](https://github.com/0furkancolak/marina-port/releases/latest) | [Unterstützen](https://github.com/sponsors/nafrucom)

[English](README.md) | [Türkçe](README.tr.md) | Deutsch

[![Version](https://img.shields.io/github/v/release/0furkancolak/marina-port)](https://github.com/0furkancolak/marina-port/releases/latest)
[![CI](https://github.com/0furkancolak/marina-port/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/marina-port/actions/workflows/ci.yml)
[![Lizenz: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

<img src="docs/ekran.png" alt="Die Live-Liste von Marina Port in einem Terminal: fünf offene Ports mit Prozess-ID, Prozessname und Adresse, die erste Zeile ist ausgewählt, die letzte Zeile nennt die Tasten.">

## Wobei es hilft

Sie starten den Entwicklungsserver und lesen „Address already in use“. Vielleicht ist es ein Prozess von gestern, der nie endete, vielleicht die Datenbank eines anderen Projekts. Also suchen Sie im Gedächtnis nach den Optionen von `lsof`, wählen eine PID aus der Ausgabe und tippen `kill`, in der Hoffnung, dass es die richtige ist.

Marina Port macht aus diesen drei Schritten einen Befehl. Es nennt das Programm beim Namen, fragt vor dem Beenden nach und prüft unmittelbar vor dem Signal, ob noch derselbe Prozess den Port hält.

## Funktionen

- **Wer den Port hält.** Port, PID, Prozessname und Adresse in einer Tabelle, für TCP und UDP.
- **Beenden mit Rückfrage.** Nach Ihrem Ja geht SIGTERM hinaus, SIGKILL nur mit `--force` und einem zweiten Ja.
- **Schutz vor Versehen.** PID 1, Marina Port selbst und seine übergeordneten Prozesse werden immer abgelehnt.
- **Live-Liste.** Im Bildschirm `watch` können Sie filtern, sortieren, Details ansehen und Prozesse beenden.
- **Was andere erreichen.** `--exposed` zeigt nur Ports, die über den eigenen Rechner hinaus lauschen.
- **Befehle für Skripte.** `free` findet einen freien Port, `wait` wartet, bis ein Port offen oder frei ist, und `--json` gibt Daten aus.
- **Details und Verbindungen.** `info` zeigt Benutzer, Ordner, Speicher und übergeordneten Prozess, `connections` zeigt, wer verbunden ist.
- **Keine Geheimnisse auf dem Bildschirm.** Argumente von Prozessen werden nie gezeigt, weil sie Passwörter enthalten können.

## Installation

**macOS und Linux** mit [Homebrew](https://brew.sh). Das Mac-Paket läuft auf Apple Silicon und Intel:

```sh
brew install 0furkancolak/tap/marina-port
```

**Windows** (x86_64) mit [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install marina-port
```

**Installationsdateien** finden Sie auf der [Seite der neuesten Version](https://github.com/0furkancolak/marina-port/releases/latest): `setup.exe` für Windows und `.deb` für Debian und Ubuntu (x86_64). Dort liegen auch ein `.tar.gz` für andere Linux-Distributionen und `SHA256SUMS`. Das Mac-Paket ist signiert und von Apple freigegeben. Die Windows-Dateien sind nicht signiert, deshalb warnt Windows beim Öffnen einer selbst heruntergeladenen Kopie.

**Aus dem Quellcode** mit Rust 1.88 oder neuer:

```sh
git clone https://github.com/0furkancolak/marina-port
cd marina-port
cargo install --path . --locked
```

Unter macOS und Linux werden `lsof` und `ps` gebraucht. macOS bringt beide mit. Unter Linux stecken sie in den Paketen `lsof` und `procps`. Windows braucht nichts weiter.

## Schnellstart

```sh
marina-port                          # offene TCP-Ports auflisten
marina-port kill 3000                # fragen, dann den Prozess auf Port 3000 beenden
marina-port watch                    # Live-Liste, q beendet sie
marina-port --exposed --notes        # was andere Rechner erreichen können
marina-port free --from 3000         # der erste freie Port
marina-port wait 3000 --timeout 30   # warten, bis der Port offen ist
```

So sieht das Beenden eines Prozesses aus:

```console
$ marina-port kill 44723
PORT   PID    PROCESS  ADDRESS
44723  30247  python3  127.0.0.1
Send SIGTERM to python3 (PID 30247)? [y/N] y
Sent SIGTERM to python3 (PID 30247).
Port 44723 is free.
```

Auch eine Liste oder ein Bereich ist möglich, etwa `marina-port 80,443,3000-3010`. Im Bildschirm `watch` filtert `/`, `x` beendet den ausgewählten Prozess nach Rückfrage, und `i` zeigt seine Details.

## Grenzen

- **Unter Windows beenden `kill` und `x` den Prozess nach Ihrem Ja sofort, er kann vorher nichts mehr speichern.** Windows kann ein Programm ohne Fenster nicht bitten, sich zu beenden.
- `--yes` beendet ohne Rückfrage. Zusammen mit `--force` gilt das auch für SIGKILL.
- Unter macOS und Linux bleiben Prozesse anderer Benutzer ohne `sudo` möglicherweise unsichtbar, ihre Ports wirken dann frei.
- `--exposed` betrachtet nur die Adresse. Eine Firewall kann den Port trotzdem sperren.
- Unter macOS und Linux bleibt zwischen der letzten Prüfung und dem Signal eine sehr kurze Lücke.
- Unter Windows laufen die Tests auf einem Windows Server 2022 von GitHub, von Hand hat es dort noch niemand benutzt. `connections --udp` und Vervollständigung für PowerShell fehlen dort.
- Unter macOS wurde es auf einem Apple M4 mit macOS 27.3 getestet. Der Intel-Teil des Mac-Pakets wurde nur mit Rosetta gestartet, nie auf einem echten Intel-Mac benutzt. Der Aufruf mit `sudo` ist ungetestet, ebenso das Öffnen eines echten Browsers mit `open`.

Die [vollständige Liste](docs/usage.md#limits) steht in der englischen Referenz.

## Dokumentation

- [Vollständige Referenz](docs/usage.md) (auf Englisch): alle Optionen und Tasten, Funktionsweise, Tests und sämtliche Grenzen
- [Änderungen](CHANGELOG.md)
- `marina-port --help` zeigt die Optionen im Terminal (auf Englisch)

## Mitwirken

Fehler und Ideen können Sie als [Issue](https://github.com/0furkancolak/marina-port/issues) melden. Vor einem Pull Request führt `cargo test --locked` die Tests aus. Sicherheitsprobleme melden Sie bitte vertraulich, wie in [SECURITY.md](SECURITY.md) beschrieben. Für alles andere gibt es die [Kontaktseite von Nafru](https://nafru.com/de/kontakt).

## Unterstützung

Wenn Marina Port Ihnen Zeit spart, können Sie die Entwicklung über [GitHub Sponsors](https://github.com/sponsors/nafrucom) unterstützen. Alle Funktionen bleiben in jedem Fall kostenlos.

## Lizenz

[Apache-2.0](LICENSE). Die Lizenzen der Software von Dritten stehen in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Entwickelt von [Nafru](https://nafru.com/de).
