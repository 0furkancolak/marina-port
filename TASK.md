# marina-port

Portu tutan süreci gösterir ve kapatır.

## Requirements

- List listening TCP ports with process name and PID; filter by port; a refreshing watch mode.
- `kill <port>` sends SIGTERM after a confirmation (or an explicit flag) and re-checks that the PID still owns the port right before signalling.
- macOS is the main target: parse `lsof -F` output, and keep the parser separate so it is tested with recorded macOS samples. Linux may read `/proc` or use `lsof`.
- The watch screen selects a row, filters the list and closes the selected process after a confirmation, with the same checks as `kill`.
- `kill --force` sends SIGTERM first and, if the process survives, SIGKILL after a separate confirmation. PID 1, the program itself and its ancestors are always refused.
- `--udp` looks at UDP ports, `--json` prints JSON, and a query for one port reports a free port with its own exit code.
- `--wide` adds the user name and the working directory. Command-line arguments are never shown, because they may contain secrets.
- PORTS accepts one port, a list or a range (`80,443,3000-3010`). `--process` and `--exposed` narrow the result, `--notes` names well-known ports and marks exposed listeners, and `--group` shows each process once.
- `kill` accepts several ports. Every port gets the same checks and its own confirmation, and one failure does not stop the others.
- `info` shows uptime, memory and the parent process; `connections` shows local and remote addresses, state and process.
- `free` prints a free port, `wait` waits until a port is open or free, and `open` opens a listening port on localhost in the browser.
- The watch screen marks opened and closed ports, sorts by any column, describes the selected process and switches between TCP and UDP. It sends SIGKILL only to a process that survived SIGTERM there, after a separate confirmation.
- `completions` prints scripts for bash, zsh and fish.
- Existing commands, their output and their exit codes stay as they are.
- Tests may only kill a process they started themselves.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
