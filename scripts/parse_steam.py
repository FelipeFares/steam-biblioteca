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
    apps = parse_appinfo(os.path.join(STEAM, 'appcache/appinfo.vdf'))
    pkgs = parse_packageinfo(os.path.join(STEAM, 'appcache/packageinfo.vdf'))
    json.dump({'apps': apps, 'packages': pkgs}, open(out, 'w', encoding='utf-8'))
    print(len(apps), 'apps', len(pkgs), 'packages')
