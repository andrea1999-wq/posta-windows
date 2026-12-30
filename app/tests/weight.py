"""How much the program weighs, web view included: memory of its own (what Task Manager shows) and processor while nobody touches it.
It walks through a few screens against the pretend server. Needs psutil; on Linux an X too. The builds for trying things out are heavier than
the published ones: what counts is one run against another."""
import os, pathlib, shutil, subprocess, sys, time
import psutil

here = pathlib.Path(__file__).resolve().parent.parent
os.chdir(here)
STEPS = [
    ('accesso', 'collega http://localhost:8099'), ('elenco', 'entra'), ('mail', 'apri 4'), ('altra', 'apri 0'), ('allegato', 'apri 4'),
    ('pdf', 'testata file/0/apri'), ('pdf-letto', 'nulla'), ('pdf-chiuso', 'pdf chiudi'), ('risposta', 'rispondi'), ('scritta', 'nulla'), ('lasciata', 'componi chiudi'),
    ('calendario', 'altro calendario'), ('nascosta', 'nascondi'), ('a-riposo', 'libera'), ('a-riposo2', 'nulla'),
]
REST = 4


def weigh(p):
    """Its own memory and that of the web view's processes, in MB; and the seconds of processor used so far."""
    own, web, cpu = 0, 0, 0.0
    for x in [p, *p.children(recursive=True)]:
        try:
            m, t = x.memory_full_info().uss, x.cpu_times()
            cpu += t.user + t.system
            if x.pid == p.pid: own = m
            else: web += m
        except (psutil.NoSuchProcess, psutil.AccessDenied): pass
    return own / 2**20, web / 2**20, cpu


out = here / 'peso'
shutil.rmtree(out, ignore_errors=True)
(out / 'segni').mkdir(parents=True)
server = subprocess.Popen([sys.executable, 'tests/fake_server.py', '8099'])
# Without somebody who manages the windows, on Linux what is in them may think it isn't seen.
manager = subprocess.Popen(['openbox']) if shutil.which('openbox') else None
time.sleep(2)
env = {**os.environ, 'POSTA_APP_DATI': str(out / 'dati'), 'POSTA_APP_SEGNI': str(out / 'segni'), 'POSTA_APP_PASSI': ';'.join(f'{a}:{b}' for a, b in STEPS)}
with open(out / 'detto.txt', 'w') as said:
    app = psutil.Popen([str(here / 'target/debug' / ('Posta.exe' if os.name == 'nt' else 'Posta'))], env=env, stdout=said, stderr=subprocess.STDOUT)
rows, end = [], time.time() + 300
print(f"{'schermata':<12}{'Posta':>8}{'web':>8}{'in tutto':>10}{'processore':>12}")
while app.is_running() and app.status() != psutil.STATUS_ZOMBIE and time.time() < end:
    for f in (out / 'segni').glob('*.vai'):
        try:
            before = weigh(app)[2]
            time.sleep(REST)
            own, web, cpu = weigh(app)
        except psutil.NoSuchProcess: break
        rows.append(f.stem)
        print(f"{f.stem:<12}{own:>5.0f} MB{web:>5.0f} MB{own + web:>7.0f} MB{(cpu - before) / REST * 100:>10.1f} %", flush=True)
        f.unlink()
    time.sleep(0.2)
if app.is_running(): app.kill()
server.kill()
if manager: manager.kill()
shutil.rmtree(out / 'dati', ignore_errors=True)
print('PDF disegnato:', 'disegnata' in (out / 'detto.txt').read_text(errors='replace'))
if len(rows) != len(STEPS):
    print((out / 'detto.txt').read_text(errors='replace')[-3000:])
    sys.exit(f'misurate {len(rows)} schermate su {len(STEPS)}')
