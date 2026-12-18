"""Parse local Steam appinfo.vdf / packageinfo.vdf (binary) into JSON."""
import struct, json, sys, os
from steam_paths import steam_path


def read_bvdf(buf, pos, keys=None):
    """Binary KeyValues. keys: string table (appinfo v29) or None (inline keys)."""
    out = {}
    while True:
        t = buf[pos]; pos += 1
        if t == 0x08:
            return out, pos
        if keys is not None:
            idx = struct.unpack_from('<I', buf, pos)[0]; pos += 4
            k = keys[idx]
        else:
            e = buf.index(b'\x00', pos); k = buf[pos:e].decode('utf-8', 'replace'); pos = e + 1
        if t == 0x00:
            v, pos = read_bvdf(buf, pos, keys)
        elif t == 0x01:
            e = buf.index(b'\x00', pos); v = buf[pos:e].decode('utf-8', 'replace'); pos = e + 1
        elif t == 0x02:
            v = struct.unpack_from('<i', buf, pos)[0]; pos += 4
        elif t == 0x03:
            v = struct.unpack_from('<f', buf, pos)[0]; pos += 4
        elif t in (0x07, 0x0A):
            v = struct.unpack_from('<Q', buf, pos)[0]; pos += 8
        else:
            raise ValueError(f'type {t} at {pos}')
        out[k] = v


def parse_appinfo(path):
    buf = open(path, 'rb').read()
    magic, universe = struct.unpack_from('<II', buf, 0)
    pos = 8
    keys = None
    if magic == 0x07564429:
        st_off = struct.unpack_from('<q', buf, pos)[0]; pos += 8
        n = struct.unpack_from('<I', buf, st_off)[0]
        p = st_off + 4; keys = []
        for _ in range(n):
            e = buf.index(b'\x00', p); keys.append(buf[p:e].decode('utf-8', 'replace')); p = e + 1
    apps = {}
    while True:
        appid = struct.unpack_from('<I', buf, pos)[0]; pos += 4
        if appid == 0:
            break
        size = struct.unpack_from('<I', buf, pos)[0]; pos += 4
        end = pos + size
        p = pos + 4 + 4 + 8 + 20 + 4 + 20
        data, _ = read_bvdf(buf, p, keys)
        apps[appid] = data.get('appinfo', data)
        pos = end
    return apps


def parse_appinfo_shard(path):
    """v42 (Steam clients since December 2026): appcache/appinfo/appinfo_00..ff.vdf. A header, a table of
    entries (app id, offset, size, length of the rest: usually 80 bytes in all), a string table, then each app's data: a 20-byte hash and
    binary KeyValues whose keys index the string table."""
    buf = open(path, 'rb').read()
    magic, _uni, _shard, _n, count, tsize, nstr, sbytes = struct.unpack_from('<8I', buf, 0)
    if magic != 0x0756442A:
        raise ValueError(f'formato desconhecido em {path}')
    sat = 0x2c + tsize
    keys, p = [], sat
    for _ in range(nstr):
        e = buf.index(b'\x00', p); keys.append(buf[p:e].decode('utf-8', 'replace')); p = e + 1
    base = sat + sbytes
    apps = {}
    p = 0x2c
    for _ in range(count):
        appid, off, size, rest = struct.unpack_from('<4I', buf, p)
        p += 16 + rest  # entries are usually 80 bytes, but not always
        data, _ = read_bvdf(buf, base + off + 20, keys)
        apps[appid] = data.get('appinfo', data)
    return apps


def read_appinfo(steam):
    d = os.path.join(steam, 'appcache', 'appinfo')
    if os.path.isdir(d):
        files = sorted(f for f in os.listdir(d) if f.startswith('appinfo_') and f.endswith('.vdf'))
        if files:
            apps = {}
            for f in files:
                apps.update(parse_appinfo_shard(os.path.join(d, f)))
            return apps
    return parse_appinfo(os.path.join(steam, 'appcache/appinfo.vdf'))


def parse_packageinfo(path):
    buf = open(path, 'rb').read()
    magic, universe = struct.unpack_from('<II', buf, 0)
    pos = 8
    pkgs = {}
    while True:
        pid = struct.unpack_from('<I', buf, pos)[0]; pos += 4
        if pid == 0xFFFFFFFF:
            break
        pos += 20 + 4
        if magic != 0x06565527:
            pos += 8
        data, pos = read_bvdf(buf, pos, None)
        pkgs[pid] = data.get(str(pid), data)
    return pkgs


if __name__ == '__main__':
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'data', 'raw.json')
    os.makedirs(os.path.dirname(out), exist_ok=True)
    STEAM = steam_path()
    apps = read_appinfo(STEAM)
    pkgs = parse_packageinfo(os.path.join(STEAM, 'appcache/packageinfo.vdf'))
    json.dump({'apps': apps, 'packages': pkgs}, open(out, 'w', encoding='utf-8'))
    print(len(apps), 'apps', len(pkgs), 'packages')
