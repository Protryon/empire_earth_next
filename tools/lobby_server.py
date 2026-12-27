"""TEST ONLY: a throwaway lobby service on loopback (ee-lobby-server on a fresh PostgreSQL database).

  python -I tools/lobby_server.py [--slot K] [--port P] [--out DIR] [--no-build]    # runs until Ctrl+C

The database server is the Docker container of tools/lobby_test_db.sh (started if needed, left running: it is
shared with the server's tests); each run creates its own database in it and drops it at the end. The service
listens on 127.0.0.1:<port>, by default BASE_PORT + 16 (K + 1) in harness slot K (tools/harness/slot.py,
EE_HARNESS_SLOT) or BASE_PORT unslotted; its public URL is http://127.0.0.1:<port>/ (the game's config.yaml then
needs lobby.allow_insecure_loopback: true), its files go to <out>/files and its log to <out>/lobby-server.log.

As a module (tools/harness/internet_game.py): `with LobbyServer(out, slot=K) as server: server.url ...`.
The binaries are built with cargo (`ee_lobby_server`, `ee_lobby_client`) into CARGO_TARGET_DIR, else build/rust.
"""
import argparse
import os
import pathlib
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE / 'harness'))
import slot as harness_slot

BASE_PORT = 37080                     # + 16 (K + 1) in slot K, as the game's own ports
DB_SCRIPT = HERE / 'lobby_test_db.sh'
DB_CONTAINER = 'ee-lobby-test-db'     # tools/lobby_test_db.sh's container
EXE = '.exe' if sys.platform == 'win32' else ''


def target_dir():
    value = os.environ.get('CARGO_TARGET_DIR')
    return pathlib.Path(value) if value else ROOT / 'build' / 'rust'


def binary(name):
    return target_dir() / 'debug' / (name + EXE)


def build(log=print):
    """cargo build of the server and the bot (debug); returns their paths."""
    cargo = shutil.which('cargo') or str(pathlib.Path.home() / '.cargo' / 'bin' / ('cargo' + EXE))
    env = dict(os.environ, CARGO_TARGET_DIR=str(target_dir()))
    log(f'lobby: cargo build -p ee_lobby_server -p ee_lobby_client (target {target_dir()})')
    subprocess.run([cargo, 'build', '-q', '-p', 'ee_lobby_server', '-p', 'ee_lobby_client', '--bins'],
                   cwd=ROOT, env=env, check=True)
    return binary('ee-lobby-server'), binary('ee-lobby-bot')


def default_port(slot):
    return BASE_PORT + harness_slot.port_offset(slot)


def admin_url():
    """The test database server's URL (EE_LOBBY_TEST_DATABASE_URL, else tools/lobby_test_db.sh start)."""
    url = os.environ.get('EE_LOBBY_TEST_DATABASE_URL')
    if url:
        return url
    out = subprocess.run(['bash', str(DB_SCRIPT), 'start'], capture_output=True, text=True, check=True).stdout
    for line in out.splitlines():
        if line.startswith('export EE_LOBBY_TEST_DATABASE_URL='):
            return line.split('=', 1)[1].strip()
    raise RuntimeError(f'{DB_SCRIPT} start printed no URL: {out!r}')


def psql(sql):
    """Runs one statement as the database server's superuser: psql in the container, else a local psql."""
    if shutil.which('docker') and subprocess.run(['docker', 'inspect', DB_CONTAINER], capture_output=True).returncode == 0:
        cmd = ['docker', 'exec', DB_CONTAINER, 'psql', '-U', 'postgres', '-v', 'ON_ERROR_STOP=1', '-qc', sql]
    elif shutil.which('psql'):
        cmd = ['psql', admin_url(), '-v', 'ON_ERROR_STOP=1', '-qc', sql]
    else:
        raise RuntimeError(f'neither the {DB_CONTAINER} container nor psql: run tools/lobby_test_db.sh start')
    subprocess.run(cmd, capture_output=True, text=True, check=True)


def with_database(url, name):
    """`url` (postgres://user:pw@host:port/db) with the database `name`."""
    head, _, tail = url.rpartition('/')
    query = '?' + tail.split('?', 1)[1] if '?' in tail else ''
    return f'{head}/{name}{query}'


def get(url, timeout=2):
    with urllib.request.urlopen(url, timeout=timeout) as response:
        return response.status, response.read().decode('utf-8', 'replace')


class LobbyServer:
    """The service for one run: a database, the process, its log. A context manager; stop() is idempotent."""

    def __init__(self, out, slot=None, port=None, server_exe=None, log=print, env=None):
        self.out = pathlib.Path(out).resolve()
        self.slot = slot
        self.port = port or default_port(slot)
        self.url = f'http://127.0.0.1:{self.port}/'
        self.server_exe = pathlib.Path(server_exe) if server_exe else binary('ee-lobby-server')
        self.log = log
        self.extra_env = env or {}
        self.database = f'ee_lobby_run_{time.strftime("%Y%m%d%H%M%S")}_{os.getpid()}'
        self.proc = None
        self.created = False

    def __enter__(self):
        self.start()
        return self

    def __exit__(self, *exc):
        self.stop()

    def start(self, timeout=60):
        if not self.server_exe.exists():
            raise RuntimeError(f'{self.server_exe} does not exist (build it: cargo build -p ee_lobby_server)')
        try:
            get(self.url + 'healthz', timeout=1)
            raise RuntimeError(f'something already answers on {self.url} (another run in this slot?)')
        except (urllib.error.URLError, ConnectionError, OSError):
            pass
        (self.out / 'files').mkdir(parents=True, exist_ok=True)
        url = with_database(admin_url(), self.database)
        psql(f'CREATE DATABASE {self.database}')
        self.created = True
        env = dict(os.environ, EE_LOBBY_DATABASE_URL=url, EE_LOBBY_LISTEN=f'127.0.0.1:{self.port}',
                   EE_LOBBY_PUBLIC_URL=self.url, EE_LOBBY_FILES_DIR=str(self.out / 'files'),
                   EE_LOBBY_NAME='Empire Earth test lobby', RUST_LOG=os.environ.get('RUST_LOG', 'info'))
        env.update(self.extra_env)
        self.log_path = self.out / 'lobby-server.log'
        self.log_file = open(self.log_path, 'wb')
        self.proc = subprocess.Popen([str(self.server_exe)], env=env, stdout=self.log_file, stderr=subprocess.STDOUT,
                                     stdin=subprocess.DEVNULL)
        end = time.monotonic() + timeout
        while True:
            if self.proc.poll() is not None:
                raise RuntimeError(f'ee-lobby-server exited ({self.proc.returncode}); see {self.log_path}')
            try:
                status, body = get(self.url + 'healthz')
                if status == 200:
                    break
            except (urllib.error.URLError, ConnectionError, OSError):
                pass
            if time.monotonic() > end:
                raise RuntimeError(f'ee-lobby-server gave no /healthz within {timeout} s; see {self.log_path}')
            time.sleep(0.2)
        self.log(f'lobby: {self.url} up (database {self.database}, pid {self.proc.pid})')
        return self

    def stop(self):
        if self.proc is not None and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        self.proc = None
        if getattr(self, 'log_file', None):
            self.log_file.close()
            self.log_file = None
        if self.created:
            try:
                psql(f'DROP DATABASE IF EXISTS {self.database} WITH (FORCE)')
            except (RuntimeError, subprocess.CalledProcessError) as error:
                self.log(f'lobby: could not drop {self.database}: {error}')
            self.created = False


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0], formatter_class=argparse.RawDescriptionHelpFormatter,
                                 epilog=__doc__.split('\n', 2)[2])
    ap.add_argument('--slot', type=int, help='the harness slot (default EE_HARNESS_SLOT): the port')
    ap.add_argument('--port', type=int, help=f'the port (default {BASE_PORT} + 16 (K + 1))')
    ap.add_argument('--out', help='the files and log directory (default build/lobby_server/<time>[-s<K>])')
    ap.add_argument('--no-build', action='store_true', help='use the built ee-lobby-server as it is')
    a = ap.parse_args()
    a.slot = harness_slot.current(a.slot)
    out = a.out or ROOT / 'build' / 'lobby_server' / (time.strftime('%Y%m%d-%H%M%S') + harness_slot.suffix(a.slot))
    if not a.no_build:
        build()
    with LobbyServer(out, slot=a.slot, port=a.port) as server:
        print(f'LOBBY {server.url} (log {server.log_path}); Ctrl+C stops it', flush=True)
        try:
            while server.proc.poll() is None:
                time.sleep(1)
            print(f'ee-lobby-server exited ({server.proc.returncode})', flush=True)
            return 1
        except KeyboardInterrupt:
            return 0


if __name__ == '__main__':
    sys.exit(main())
