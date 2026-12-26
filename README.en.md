<img src="assets/logo/logo.svg" alt="marina-port logo: a rope around a mooring bollard" width="120">

# marina-port

Shows which process holds a TCP or UDP port, and closes it once you confirm. A terminal program for macOS, Linux and Windows.

[Türkçe](README.md) (the full documentation)

## Features

- Lists listening ports with process name, PID and address. Filters by port, range, process name or exposure to the network.
- Keeps the list live on screen, where you can filter, sort, inspect and close processes.
- Closes the process behind a port with SIGTERM, and with SIGKILL only after a second confirmation. Windows has no signals, so there it is ended at once.
- Shows connections, finds a free port, and waits for a port to open or close.

Every signal is preceded by a fresh check that the same process still holds the port. PID 1, marina-port itself and its parent processes are always refused. Command-line arguments of processes are never shown, because they may contain secrets.

## Install

**macOS and Linux**, with [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel:

```sh
brew install 0furkancolak/tap/marina-port
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install marina-port
```

Installers are on [the page of the latest release](https://github.com/0furkancolak/marina-port/releases/latest): `-setup.exe` for Windows, `.deb` for Debian and Ubuntu. The Windows file is not signed, so Windows warns when it is opened.

On macOS and Linux you need `lsof` and `ps`. macOS includes both. On Linux they are in the packages `lsof` and `procps`. Windows needs nothing else.

From a package: download the archive for your system from [Releases](https://github.com/0furkancolak/marina-port/releases), unpack it and copy `marina-port` to a folder in your `PATH`, such as `/usr/local/bin`. `SHA256SUMS` holds the checksums. The Mac package is signed and approved by Apple. The Windows package is not signed, so Windows warns when a copy downloaded by hand is opened.

From source, with Rust 1.88 or newer:

```sh
git clone https://github.com/0furkancolak/marina-port
cd marina-port
cargo install --locked --path .
```

## Examples

```sh
marina-port                          # list listening TCP ports
marina-port 80,443,3000-3010         # only these ports
marina-port --process node --wide    # by process name, with user and directory
marina-port --exposed --notes        # what other machines may reach
marina-port watch                    # live list, q quits
marina-port kill 3000                # ask, then send SIGTERM
marina-port kill 3000 --force        # ask again before SIGKILL if it survives
marina-port info 3000                # uptime, memory, parent process
marina-port connections 5432         # who is connected
marina-port free --from 3000         # first free port
marina-port wait 3000 --timeout 30   # for scripts
marina-port open 3000                # open it in the browser
```

`marina-port --help` lists every option, the keys of `watch` and the exit codes.

## Windows

- **Windows cannot ask a program without a window to end, so `kill` and `x` end the process at once, after your yes. It cannot save anything first.** `--force` and `X` change nothing there.
- The list comes from Windows itself (`GetExtendedTcpTable`, `GetExtendedUdpTable`) and shows the ports of all users without administrator rights. Ending a process of another user or a service needs a terminal with administrator rights.
- Windows itself (PID 4) and processes that the system cannot run without are refused.
- Missing: `connections --udp`, because Windows does not tell which UDP sockets are connected, and completions for PowerShell. User and directory stay `-` for processes that you may not read.
- If a process has ended while another one keeps its socket open, the list shows `(ended)` and `kill` refuses, because its PID may belong to an unrelated process by now. After the system clock was set back, a running process may look like that, too.
- UDP sockets that are connected to a single peer appear in the list as well.

## Limits

- Tried on macOS 27.3, Apple M4, built from source. Not tried there: `sudo`, the ready-made package, opening a real browser with `open`, and fish completion. The Intel half of the package was tried with Rosetta, not on a real Intel Mac.
- The tests also run on GitHub's Windows Server 2022 machine, nobody has used the program there by hand. Not tried on Windows: a real browser with `open`, closing the window during `watch`, colours, and processes of other users.
- On macOS and Linux, processes of other users may be invisible without `sudo`, and their ports then look free.
- `--exposed` looks only at the address. A firewall may still block the port.
- On macOS and Linux, a very short gap remains between the last check and the signal. On Windows the process is held open, so its PID cannot pass to another one.

The [Turkish README](README.md) has the complete list.

## License

[Apache-2.0](LICENSE). The licenses of the libraries it uses are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
