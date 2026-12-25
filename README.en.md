<img src="assets/logo/logo.svg" alt="marina-port logo: a rope around a mooring bollard" width="120">

# marina-port

Shows which process holds a TCP or UDP port, and closes it once you confirm. A terminal program for macOS and Linux.

[Türkçe](README.md) (the full documentation)

## Features

- Lists listening ports with process name, PID and address. Filters by port, range, process name or exposure to the network.
- Keeps the list live on screen, where you can filter, sort, inspect and close processes.
- Closes the process behind a port with SIGTERM, and with SIGKILL only after a second confirmation.
- Shows connections, finds a free port, and waits for a port to open or close.

Every signal is preceded by a fresh check that the same process still holds the port. PID 1, marina-port itself and its parent processes are always refused. Command-line arguments of processes are never shown, because they may contain secrets.

## Install

You need `lsof` and `ps`. macOS includes both. On Linux they are in the packages `lsof` and `procps`.

From a package: download the archive for your system from [Releases](https://github.com/0furkancolak/marina-port/releases), unpack it and copy `marina-port` to a folder in your `PATH`, such as `/usr/local/bin`. `SHA256SUMS` holds the checksums. If macOS blocks a package that Apple has not checked, you can allow this one program with `xattr -d com.apple.quarantine marina-port`.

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

## Limits

- Tried on macOS 27.3, Apple M4, built from source. Not tried there: `sudo`, the ready-made package, opening a real browser with `open`, and fish completion. Not tried on an Intel Mac.
- Processes of other users may be invisible without `sudo`, and their ports then look free.
- `--exposed` looks only at the address. A firewall may still block the port.
- A very short gap remains between the last check and the signal.

The [Turkish README](README.md) has the complete list.

## License

[MIT](LICENSE). The licenses of the libraries it uses are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
