# marina-port

Portu tutan süreci gösterir ve kapatır.

## Requirements

- List listening TCP ports with process name and PID; filter by port; a refreshing watch mode.
- `kill <port>` sends SIGTERM after a confirmation (or an explicit flag) and re-checks that the PID still owns the port right before signalling.
- macOS is the main target: parse `lsof -F` output, and keep the parser separate so it is tested with recorded macOS samples. Linux may read `/proc` or use `lsof`.
- Tests may only kill a process they started themselves.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
