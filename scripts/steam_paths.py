"""Find the Steam install folder and the signed-in account without hard-coding them.

Overrides: environment variables STEAM_PATH and STEAM_ACCOUNT (the numeric folder under Steam/userdata).
"""
import os, re

STEAM_ID64_BASE = 76561197960265728


def steam_path():
    if os.environ.get('STEAM_PATH'):
        return os.environ['STEAM_PATH']
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Valve\Steam') as k:
            return winreg.QueryValueEx(k, 'SteamPath')[0]
    except Exception:
        pass
    for p in (r'C:/Program Files (x86)/Steam', os.path.expanduser('~/.steam/steam'),
              os.path.expanduser('~/Library/Application Support/Steam')):
        if os.path.isdir(p):
            return p
    raise SystemExit('Steam não encontrada: defina a variável STEAM_PATH.')


def account_id(steam=None):
    """The most recently signed-in account, as the folder name under userdata."""
    if os.environ.get('STEAM_ACCOUNT'):
        return os.environ['STEAM_ACCOUNT']
    steam = steam or steam_path()
    try:
        txt = open(os.path.join(steam, 'config', 'loginusers.vdf'), encoding='utf-8', errors='replace').read()
        for sid, body in re.findall(r'"(\d{17})"\s*\{([^}]*)\}', txt):
            if re.search(r'"MostRecent"\s*"1"', body):
                return str(int(sid) - STEAM_ID64_BASE)
    except OSError:
        pass
    users = [u for u in os.listdir(os.path.join(steam, 'userdata')) if u.isdigit() and u != '0']
    if len(users) == 1:
        return users[0]
    raise SystemExit('Mais de uma conta Steam neste PC: defina a variável STEAM_ACCOUNT.')
