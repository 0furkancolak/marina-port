<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Marina Port logo">

<h1>Marina Port</h1>

Shows which process holds a TCP or UDP port, and closes it once you confirm.

[Website](https://marina-port.nafru.com/en/) | [Download](https://github.com/0furkancolak/marina-port/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

English | [Türkçe](README.tr.md) | [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/0furkancolak/marina-port)](https://github.com/0furkancolak/marina-port/releases/latest)
[![CI](https://github.com/0furkancolak/marina-port/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/marina-port/actions/workflows/ci.yml)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

<img src="docs/ekran.png" alt="The live list of Marina Port in a terminal: five listening ports with process ID, process name and address, the first row selected, and the keys in the last line.">

## The problem it solves

You start the dev server and read "Address already in use". Maybe a process from yesterday never ended, maybe it is the database of another project. So you try to remember the options of `lsof`, pick a PID from the output and type `kill`, hoping it is the right one.

Marina Port turns those three steps into one command. It shows the program by name, asks before it closes anything, and checks right before the signal that the same process still holds the port.

## Features

- **Who holds the port.** Port, PID, process name and address in one table, for TCP and UDP.
- **Closing with a question.** It sends SIGTERM after your yes, and SIGKILL only with `--force` and a second yes.
- **Protection against mistakes.** PID 1, Marina Port itself and its parent processes are always refused.
- **Live list.** On the `watch` screen you can filter, sort, look at details and close a process.
- **What others can reach.** `--exposed` shows only the ports that listen beyond your own computer.
- **Commands for scripts.** `free` finds a free port, `wait` waits for a port to open or close, and `--json` prints data.
- **Details and connections.** `info` shows user, folder, memory and parent process, and `connections` shows who is connected.
- **No secrets on screen.** Command line arguments of processes are never shown, because they may contain passwords.

## Install

**macOS and Linux**, with [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel:

```sh
brew install 0furkancolak/tap/marina-port
```

**Windows** (x86_64), with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install marina-port
```

**Installers** are on the [page of the latest release](https://github.com/0furkancolak/marina-port/releases/latest): `setup.exe` for Windows and `.deb` for Debian and Ubuntu (x86_64). A `.tar.gz` for other Linux distributions and `SHA256SUMS` are there as well. The Mac package is signed and approved by Apple. The Windows files are not signed, so Windows warns when you open a copy that you downloaded yourself.

**From source**, with Rust 1.88 or newer:

```sh
git clone https://github.com/0furkancolak/marina-port
cd marina-port
cargo install --path . --locked
```

On macOS and Linux it needs `lsof` and `ps`. macOS includes both. On Linux they are in the packages `lsof` and `procps`. Windows needs nothing else.

## Quick start

```sh
marina-port                          # list the listening TCP ports
marina-port kill 3000                # ask, then close the process on port 3000
marina-port watch                    # live list, q quits
marina-port --exposed --notes        # what other machines may reach
marina-port free --from 3000         # the first free port
marina-port wait 3000 --timeout 30   # wait until the port opens
```

Closing a process looks like this:

```console
$ marina-port kill 44723
PORT   PID    PROCESS  ADDRESS
44723  30247  python3  127.0.0.1
Send SIGTERM to python3 (PID 30247)? [y/N] y
Sent SIGTERM to python3 (PID 30247).
Port 44723 is free.
```

A list or a range works too, such as `marina-port 80,443,3000-3010`. On the `watch` screen, `/` filters, `x` closes the selected process after a question and `i` shows its details.

## Limits

- **On Windows, `kill` and `x` end the process at once after your yes, and it cannot save anything first.** Windows cannot ask a program without a window to end.
- `--yes` closes without a question. Together with `--force` that includes SIGKILL.
- On macOS and Linux, processes of other users may be invisible without `sudo`, and their ports then look free.
- `--exposed` looks only at the address. A firewall may still block the port.
- On macOS and Linux a very short gap remains between the last check and the signal.
- On Windows the tests run on a Windows Server 2022 machine of GitHub, and nobody has used it there by hand. `connections --udp` and completions for PowerShell are missing there.
- On macOS it was tried on an Apple M4 with macOS 27.3. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac. Running it with `sudo` is untried, and so is opening a real browser with `open`.

The [full list](docs/usage.md#limits) is in the reference.

## Documentation

- [Full reference](docs/usage.md): every option and key, how it works, how it was checked, all limits
- [Changelog](CHANGELOG.md)
- `marina-port --help` shows the options in the terminal

## Contributing

Bug reports and ideas are welcome as an [issue](https://github.com/0furkancolak/marina-port/issues). Before a pull request, please run `cargo test --locked`. Please report security problems privately, as described in [SECURITY.md](SECURITY.md). For everything else there is the [Nafru contact page](https://nafru.com/en/contact).

## Support

If Marina Port saves you time, you can support its development through [GitHub Sponsors](https://github.com/sponsors/nafrucom). Every feature stays free either way.

## Licence

[Apache-2.0](LICENSE). The licences of third party software are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Made by [Nafru](https://nafru.com/en).
