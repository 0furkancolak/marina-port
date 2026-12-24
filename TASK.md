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
- Tests may only kill a process they started themselves.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
