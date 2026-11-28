# 18. A local Dolt server per ledger store, behind a switch

Date: 2026-10-21

## Status

Accepted. Amended by [ADR 0035](0035-ledger-state-is-in-one-home-per-repo-outside-the-code-repo.md): the server belongs to the ledger home, so two clones of one repo share it.

ADR 0014 (Dolt is the store) and ADR 0017 (the ledger is a file remote carried by plain
git) stand. This ADR changes how `tsk` sends SQL to the store on one machine, and nothing
about what is sent between clones.

## Context

Every SQL batch of a `tsk` command starts a `dolt sql` process, and nearly all of that
cost is the process start. A Dolt server on the same machine serves a query on a socket,
and Dolt can run fetch, push and merge as SQL procedures. A remote server is ruled out. A
long-lived local process is accepted.

## Decision

1. **The server is on by default, behind a switch.** The precedence is
   `TSK_DOLT_SERVER` (`on` or `off`), then `[ledger] server` in the user config file
   (`${XDG_CONFIG_HOME:-$HOME/.config}/tsk/config.toml`), then the default, which is on. A
   value that is neither `on` nor `off` counts as unset. With the switch off, no server
   starts and every statement is a `dolt sql` process. `tsk ledger server status` prints
   the switch and where it came from. `tsk config ledger-server` with no argument prints
   `ledger server: on|off` and `source:` as `environment (TSK_DOLT_SERVER)`,
   `user config (<path>)` or `default`. With `on` or `off` it writes `[ledger] server` in
   the user config file and keeps the other keys and the comments of the file. The
   environment variable wins over the file.
2. **One `dolt sql-server` for each ledger store, started by the first command that needs
   it.** A command takes a file lock (`dolt-server.lock` in the ledger home), starts a
   supervisor, and waits until `select 1` succeeds. Two commands that start at once start
   one server. The supervisor is `tsk ledger server run`, detached with `setsid`. It
   starts `dolt sql-server` from a generated configuration file, writes the pid file
   (`dolt-server.pid`, with the pids, the socket, the port and the state), and keeps the
   server's log in `dolt-server.log`.
3. **A Unix socket for `tsk`, and a loopback port that Dolt requires.** `tsk` connects to
   `<store>/.tsk-dolt.sock`. When that path is longer than 100 bytes (a Unix socket path
   cannot be longer), the socket is `/tmp/tsk-dolt-<uid>-<hash>.sock`. Dolt does not start
   without a TCP port (it rejects port 0 and -1, and accepts 1024 to 65535), so the
   configuration binds `127.0.0.1` on a free port that the supervisor picks, and picks
   again when the bind fails. Dolt's default `root` user has no password, so any local user
   who can connect to the loopback port can open the store. The socket inherits the
   permissions of the store directory. A shared machine is not the target of `tsk`, and the
   port exists only while the server runs.
4. **A MySQL client in `tsk`, with no new crate.** `cli/src/ledger/store/mysql.rs`
   implements the handshake of the empty `root` password, `COM_QUERY`, text result sets,
   and multi statements. It turns each value into the JSON that `dolt sql -r json` prints
   (numbers for integers and floats, strings for decimals and everything else, no key for
   NULL), so the code that reads rows does not depend on which path made them. The `mysql`
   crate adds many dependencies for a client that needs one Unix socket and no TLS. The
   cost of the client is code to keep, and its tests run against a Dolt server.
5. **The server runs every SQL batch:** `rows`, `rows_each`, `rows_each_after` and the
   write transactions of `exec`, on one connection that the process keeps. The Dolt commit
   is `call dolt_commit` inside the batch. It also runs the `dolt` commands that have a
   procedure: `fetch` (`dolt_fetch`), `push` (`dolt_push`), `reset --hard`, `clean`,
   `add -A`, `commit -m`, `merge`, `merge --no-commit` and `merge --abort`. A merge runs
   with `dolt_allow_commit_conflicts` and `dolt_force_transaction_commit` set for its
   statement, so a conflict stays in the working set for `merge_remote` to read from
   `dolt_conflicts` and abort, as `dolt merge` does. The error text of `dolt_push` is the
   text of `dolt push`, including the words that the retry loop looks for. The commit
   identity is set on each connection from the same places `dolt` reads it:
   `DOLT_AUTHOR_NAME` and its siblings, then the global Dolt configuration.
6. **`dolt init`, `clone`, `remote add` and `remove`, `config` and `version` stay on the
   command line.** All of them run in a store with no server, or are rare. `tsk` does not
   run `dolt gc`. A store whose `origin` is Dolt's git blobstore (transport `git-remote`)
   stays on the command line for everything: its fetch and push start git, and they must
   start it with the environment of the command that asked, not of the command that
   started the server.
7. **A dead, stale or hung server is replaced.** A command first connects and runs
   `select 1`, with a 5 s limit (`TSK_DOLT_SERVER_PROBE_SECS`). If that works, nothing
   else happens. If the socket file exists and the connection fails, the server is stale
   (a crash, `kill -9`, a container that stopped): under the lock, `tsk` removes the
   socket, the pid file and Dolt's own record, and starts a new server. If the connection
   or `select 1` times out, the server is unresponsive (`SIGSTOP`, or a stuck process):
   under the lock, `tsk` kills the supervisor and the server with `SIGKILL`, checking
   first that the pids are those of this store's processes by their command lines, and
   starts a new one. A statement has 120 s (`TSK_DOLT_SERVER_QUERY_SECS`) and a fetch or
   push 600 s (`TSK_DOLT_SERVER_NETWORK_SECS`). A read that loses its connection runs again
   on a new one. A write that loses its connection fails with an error, because it may
   have applied. A pid file whose store was deleted and made again is not used: the device
   and inode of the `.dolt` directory are in the file, and a store with other numbers is a
   different store.
8. **A server that cannot be reached or started falls back to the command line.** The
   causes are no `dolt` on the path, a start that dies or times out after 30 s, and
   something else that has the store open. The command runs its statements through the
   `dolt` command line instead. The first failure in a process prints one line on stderr,
   `note: the Dolt server could not be used (<reason>); running dolt directly.
   TSK_DOLT_SERVER=off stops tsk from trying.`, and the remainder of the process does not
   retry. A failure of the server never fails a command that works without it. A statement
   that the server ran and that failed is an error, and does not fall back.
9. **Hibernation.** A Claude Code cloud session that hibernates loses every process and
   keeps the files. The `SessionStart` hook runs again on resume. `tsk thread
   session-start` checks the server before it does anything else: a live server costs one
   connection and one `select 1`, and a dead or stale one is replaced in the background,
   so the refresh that follows, and the first command after the hook, find it running or
   starting. The hook prints its JSON without waiting for the server, and a hook never
   fails because of the server. A clone with no ledger store yet starts no server, and
   neither does a store that does not use a file remote.
10. **Idle stop, in `tsk`.** Dolt has no option to stop an idle server. The supervisor
    reads the modification time of a file that every `tsk` connection touches
    (`dolt-server.seen`). After 1800 s with no touch (`TSK_DOLT_SERVER_IDLE_SECS`) it
    reads the server's process list, and stops the server with `SIGTERM` when no
    connection but its own is open. It also stops the server when the store directory is
    gone, so a deleted store does not keep a process or its files alive, and when asked to
    stop.
11. **The `dolt` command line beside the server is read only, on purpose.** The supervisor
    deletes `.dolt/sql-server.info` once the server answers. A `dolt` command that finds
    that file hands its work to the server through the loopback port, and the answer to
    `dolt sql -r json` then has every number as a string (`"c":"1"`, where the command
    prints `"c":1` when it opens the store itself), which breaks code that reads counts
    with `as_i64`. Without the file, `dolt` opens the store read only, because the server
    holds it for writing: reads return typed JSON, and a write fails with `cannot update
    manifest: database is read only`. A `tsk` with the switch off stops the server of a
    store when a `dolt` write is refused as read only, and runs the write again.
12. **Commands.** `tsk ledger server status|start|stop`. `status` prints the state, the
    pids, the socket, the port, the idle time, the log and the switch. `start` also works
    with the switch off, for inspection. `run` is the supervisor and is hidden.

## Consequences

- With the switch on, a command makes no `dolt` process for its SQL. A command that
  crosses the network gains the `dolt` starts and no more.
- Each server uses memory while it runs. The test fixtures set a short idle time and stop
  their servers when they are dropped.
- The git steps are unchanged: a publish still costs its two `git push` calls and the
  `git fetch` for the network.
- The server code is for Unix only (Linux and macOS, the targets of the release builds):
  `setsid`, `flock`, `kill` and `send` are provided by `libc`, which the crate already
  used, and the client uses `std::os::unix`.

## Alternatives not taken

- **The `mysql` crate.** See decision 4.
- **A server without a loopback port.** Dolt does not offer one.
- **Leaving Dolt's `sql-server.info` in place.** It keeps `dolt status` and `dolt sql`
  working for a person, at the cost of the typed JSON that code reading counts relies on.
  A person who needs the command line to write stops the server first.
- **A stop timer inside Dolt.** None exists.
- **One server for all ledgers.** A server serves a directory of databases. One server for
  each store keeps a deleted store from being served by another process, and keeps the
  lock and the pid files beside the store they describe.
