# Marina Port: full reference

[Back to the README](../README.md) | English | [Türkçe](usage.tr.md)

## Installing a package by hand

On macOS, `brew install 0furkancolak/tap/marina-port` installs the program. On Windows, the `-setup.exe` or Scoop does. For Linux the [Releases](https://github.com/0furkancolak/marina-port/releases) page has a `.deb` and a `.tar.gz`. Unpack the `.tar.gz` and copy the file `marina-port` to a folder on your `PATH`, such as `/usr/local/bin`. `SHA256SUMS` holds the checksums. The Mac package is signed and approved by Apple. The Windows package is not signed, so Windows warns when a copy that was downloaded by hand is opened.

## Running it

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

| Command | What it does |
| --- | --- |
| `marina-port` or `marina-port list` | Lists all listening ports |
| `marina-port 3000` or `marina-port list 3000` | Shows only port 3000 |
| `marina-port watch [3000] [--interval 5]` | Shows the list live. The default interval is 2 seconds, and `--interval=5` works too |
| `marina-port kill 3000` | Asks, then sends SIGTERM |
| `marina-port kill 3000,8080` | Checks and asks for each port separately. Accepts at most 20 occupied ports at a time |
| `marina-port kill 3000 --force` | If SIGTERM is not enough, asks again and sends SIGKILL after a yes |
| `marina-port kill 3000 --yes` | Sends without asking. Together with `--force` it does not ask before SIGKILL either |
| `marina-port info 3000` | Shows the user, folder, running time, memory and parent of the process |
| `marina-port connections [5432]` | Lists connections with local and remote address, state and process. The port is looked for at both ends |
| `marina-port free [--from 3000]` | Prints the first free TCP port, starting at the given one |
| `marina-port wait 3000 [--until open\|free] [--timeout 60]` | Waits until the port is open or free. The exit code is 1 when the time runs out |
| `marina-port open 3000` | Opens the listening port in the browser as `http://localhost:3000`. Uses `https` for 443 and 8443 |
| `marina-port completions zsh` | Prints a completion script for bash, zsh or fish |

`list`, `watch`, `kill`, `info` and `connections` also accept a list or a range instead of one port: `3000-3010`, `80,443` or `80,443,3000-3010`.

| Option | What it does | Commands |
| --- | --- | --- |
| `--udp` | Looks at UDP ports instead of TCP ports | `list`, `watch`, `kill`, `info`, `connections`, `wait` |
| `--process node` | Shows processes whose name contains `node`, in upper or lower case | `list`, `watch`, `connections` |
| `--exposed` | Shows only those that listen on more than local addresses such as `127.0.0.1` and `::1` | `list`, `watch` |
| `--wide` | Adds the user name and the working directory of the process | `list`, `watch` |
| `--notes` | Adds what usually runs on the port (such as postgres for 5432) and marks those that are open to the network | `list`, `watch` |
| `--group` | Shows each process on one line with all its ports. Cannot be used with `--notes` | `list` |
| `--json` | Prints the result as one JSON array | `list`, `info`, `connections` |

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

An unknown user or folder is `-` in the table and `null` in JSON. Command line arguments may contain secrets, so no output shows them.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Done. This includes an empty list when no port was named |
| 1 | An error, no confirmation, or the port did not become free |
| 2 | Wrong arguments |
| 3 | `list`, `info` or `connections` found nothing for the port, the process or `--exposed` |

If the reader of the output of `kill` closes before the signal, no signal is sent and the code is 1. If it closes after the signal, the work is finished and the code shows the result.

### Shell completion

For zsh this line goes into `~/.zshrc`, after the call of `compinit`:

```sh
source <(marina-port completions zsh)
```

The bash 3.2 of macOS does not support this form. For bash, the line `eval "$(marina-port completions bash)"` goes into `~/.bashrc`. For fish, write the output to `~/.config/fish/completions/marina-port.fish`. Commands, options and fixed values are completed, port numbers are not.

### Keys of `watch`

| Key | What it does |
| --- | --- |
| Arrow keys, Page Up, Page Down, Home, End | Selects a row and moves through the list |
| `/` | Starts typing a filter. It searches the visible columns in upper and lower case. Enter keeps the filter, Esc clears it |
| `x` | Asks whether to close the selected process. Only `y` confirms, every other key cancels |
| `X` | Asks separately whether to send SIGKILL to a process that survived `x`. It does not work for other processes |
| `i` | Opens and closes the details of the selected process |
| `s`, `r` | Sorts by the next column, reverses the order |
| `u` | Switches between TCP and UDP |
| `q` or Esc | Quits. If there is a filter, Esc clears it first |

A port that was opened is green for 5 seconds. A port that was closed leaves the list at once and is named in the status line for 5 seconds, for example `closed: 3000 node`. Addresses that are open to the network are yellow.

If the list does not fit on the screen, the status line says which rows are visible, for example `rows 1-20 of 53`.

## Windows

- **Windows cannot ask a program without a window to end. `kill` and `x` end the process at once after the confirmation, and it cannot save anything.** The question reads `End without saving: node (PID 42)? [y/N]`. `--force` and `X` change nothing here.
- The list comes from Windows itself (`GetExtendedTcpTable`, `GetExtendedUdpTable`). The ports of all users are visible without administrator rights. Ending a process of another user or a service needs a terminal that was opened as administrator.
- Windows itself (PID 4) and processes that the system cannot run without are refused.
- The process is opened and held before the last scan. Its PID cannot pass to another process meanwhile.
- **Missing:** `connections --udp` (Windows does not tell which UDP socket is connected, so the program says that and exits with code 1) and a completion script for PowerShell.
- The user and folder of processes that you may not read appear as `-`.
- UDP sockets that are connected to a single peer are in the list too.
- If the process of a port has ended but another process still holds the port open, its name appears as `(ended)`.

## How it works

This section describes macOS and Linux. The differences are under [Windows](#windows).

1. It runs `lsof -nP -w +c 0 -iTCP -sTCP:LISTEN -FpcLfnT`. For UDP the selection is `-iUDP`. `--wide` also asks for the folders with `lsof -a -dcwd`. Both platforms use the same commands. macOS always calls `/usr/sbin/lsof` and `/bin/ps`, and Linux looks for both on the `PATH`. `connections` uses the same command with `-sTCP:^LISTEN`. Running time, memory and parent process come from `ps`, and of its output only the name of the process is used.
2. If these programs take longer than 5 seconds or print more than 4 MiB, they are closed and an error is reported.
3. The output is parsed in `src/lsof/`. An unexpected line is an error and is not skipped in silence. Control characters in process names do not reach the screen.
4. Before closing, PID 1 (`launchd` or `init`), the program itself and its parent processes (such as the shell and the terminal) are refused. The parents are found with `ps`, and if that fails no signal is sent.
5. Right before every signal the port is scanned again. If the PID and the process name are no longer at the same port, no signal is sent. Closing from the `watch` screen goes through the same checks.
6. After the signal it waits up to 3 seconds for the port to become free. If it does not, the program says who holds it.
7. SIGKILL goes only to a process that already received SIGTERM and still holds the port. It does not go to a new process that took over the port meanwhile.
8. `free` and `wait` look at the result of `lsof` first. Ports of other users may be missing there, so they also try to connect, only to the local addresses `127.0.0.1` and `::1`. `free` also tests the port by opening it for a moment on the local address, not on the network.

If several processes hold the port, `kill` shows all of them in the question, and the confirmation covers all. With several ports, one that stays open does not stop the others. Those that stayed open are named at the end and the code is 1. `watch` closes only the process of the selected row.

## Limits

- **Tried on macOS:** built from source and tried on macOS 27.3, Apple M4. The TCP and UDP lists and the connections were compared with the output of `lsof`. `kill` and closing from `watch` were tried only with processes started for that purpose. The program is untried with `sudo` and from the ready-made package. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac.
- **Tried on Windows:** the tests run on a Windows Server 2022 machine of GitHub, and nobody has used the program there by hand. The list, `info`, `kill`, `watch` in the console and Ctrl+Break were tested. A real browser with `open`, closing the window during `watch`, colours and processes of other users are **untried**.
- **Opening a real browser with `open` is untried.** The tests use a stand-in for `xdg-open` on Linux.
- **Shell completion:** bash (including the 3.2 of macOS) and zsh were tried on macOS. fish was tried only on Linux. CI tests only the behaviour of bash.
- macOS cuts process names after 31 characters, and the name of the parent process in `info` after 16.
- `--exposed` looks only at the listening address. A firewall may still block the port.
- `--notes` guesses from the port number. The column `PROCESS` shows what really runs there.
- `free` does not reserve a port. Another program can take it before you use it. It works only for TCP.
- Without `sudo`, `free` and `wait` may miss a port on which another user listens only at a network address. For UDP, `wait` looks only at the result of `lsof`.
- On macOS and Linux processes of other users may be invisible without `sudo`. The port then looks free. On macOS this is true of the ports of `launchd` and of some VPN programs.
- UDP sockets that are connected to a single peer are not in the output of `list`. `connections --udp` shows them.
- UDP has no listening state. Every socket that is bound to a port and accepts packets from anyone is listed.
- On macOS and Linux a very short gap remains between the last scan and the signal. If the PID passes to another process in it, this goes unnoticed.
- `launchd` or a similar manager can start the process again. If the port stays occupied because of that, the new process is named.
- `X` in `watch` works only for the last process that received SIGTERM through `x` on the same screen.
- If `watch` is closed right after the confirmation, the signal is still sent, but its result is not shown.
- If a signal from outside interrupts `list` or `kill`, an `lsof` that hangs at that moment can stay behind. `watch` also closes its `lsof` process when it quits.
- The tests that try errors of `lsof` with a stand-in run only on Linux.
