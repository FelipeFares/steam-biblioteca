"""Full refresh: re-read the Steam cache, fetch HLTB for new games only, rebuild site/games.json."""
import os, subprocess, sys

# The desktop app reads this output as UTF-8; Windows pipes default to cp1252.
sys.stdout.reconfigure(encoding='utf-8')
ENV = dict(os.environ, PYTHONIOENCODING='utf-8')

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
steps = [
    ('Lendo o cache da Steam', ['parse_steam.py', os.path.join(ROOT, 'data', 'raw.json')]),
    ('Montando a lista de jogos', ['build_library.py']),
    ('Buscando duração dos jogos novos', ['hltb.py']),
    ('Gerando os dados do site', ['merge.py']),
]
for label, args in steps:
    print('ETAPA', label, flush=True)
    r = subprocess.run([sys.executable, os.path.join(HERE, args[0])] + args[1:], cwd=ROOT, env=ENV)
    if r.returncode:
        print('FALHOU', label, flush=True)
        sys.exit(1)
print('PRONTO', flush=True)
