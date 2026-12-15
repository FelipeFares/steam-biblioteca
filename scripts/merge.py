"""Merge library + HLTB into site/games.json, classifying each game by style and mechanics from Steam tags."""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from hltb import MIN_SIM

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D = os.path.join(ROOT, 'data')

# Style = main way the game plays. Order matters: first match on the game's top tags wins (weighted by tag rank).
STYLES = [
    ('souls', 'Soulslike e Metroidvania', ['Souls-like', 'Metroidvania', 'Soulslike']),
    ('rogue', 'Roguelike e Roguelite', ['Roguelike', 'Roguelite', 'Action Roguelike', 'Roguelike Deckbuilder', 'Traditional Roguelike', 'Bullet Heaven']),
    ('cards', 'Cartas e Tabuleiro', ['Card Game', 'Deckbuilding', 'Card Battler', 'Board Game', 'Tabletop', 'Trading Card Game', 'Chess']),
    ('jrpg', 'JRPG', ['JRPG']),
    ('crpg', 'RPG tático e CRPG', ['CRPG', 'Party-Based RPG', 'Tactical RPG', 'Turn-Based Tactics', 'Dungeon Crawler']),
    ('arpg', 'RPG de ação', ['Action RPG', 'Hack and Slash', 'Looter Shooter', 'Loot']),
    ('rpg', 'RPG de mundo aberto', ['RPG', 'Open World', 'Western RPG']),
    ('fps', 'Tiro em primeira pessoa', ['FPS', 'Boomer Shooter', 'Hero Shooter', 'Arena Shooter', 'Tactical']),
    ('shooter', 'Tiro em terceira pessoa e arcade', ['Third-Person Shooter', 'Shoot \'Em Up', 'Bullet Hell', 'Twin Stick Shooter', 'Top-Down Shooter', 'Shooter']),
    ('stealth', 'Ação e furtividade', ['Stealth', 'Action-Adventure', 'Character Action Game', 'Spectacle fighter']),
    ('fight', 'Luta e beat \'em up', ['Fighting', 'Beat \'em up', '2D Fighter', '3D Fighter', 'Martial Arts']),
    ('horror', 'Terror e sobrevivência', ['Horror', 'Survival Horror', 'Psychological Horror']),
    ('survival', 'Sobrevivência e crafting', ['Survival', 'Crafting', 'Sandbox', 'Base Building', 'Open World Survival Craft', 'Colony Sim']),
    ('strategy', 'Estratégia (RTS, 4X, grande estratégia)', ['RTS', '4X', 'Grand Strategy', 'Turn-Based Strategy', 'Real Time Tactics', 'Wargame', 'Strategy', 'Tower Defense', 'Auto Battler']),
    ('sim', 'Simulação e gestão', ['City Builder', 'Management', 'Automation', 'Simulation', 'Building', 'Farming Sim', 'Life Sim', 'Economy', 'Driving']),
    ('race', 'Corrida e esportes', ['Racing', 'Sports', 'Football (Soccer)', 'Basketball', 'Skateboarding', 'Golf']),
    ('platform', 'Plataforma', ['Platformer', 'Precision Platformer', '3D Platformer', '2D Platformer', 'Runner']),
    ('puzzle', 'Puzzle', ['Puzzle', 'Puzzle Platformer', 'Logic', 'Hidden Object', 'Escape Room', 'Match 3']),
    ('story', 'Narrativa e aventura', ['Visual Novel', 'Point & Click', 'Walking Simulator', 'Interactive Fiction', 'Story Rich', 'Adventure', 'Detective', 'Choices Matter']),
    ('multi', 'Multiplayer online', ['MOBA', 'Battle Royale', 'PvP', 'MMORPG', 'Massively Multiplayer', 'Multiplayer', 'Party Game', 'Co-op']),
    ('casual', 'Casual e arcade', ['Casual', 'Arcade', 'Clicker', 'Idle', 'Rhythm', 'Music']),
]
STYLE_OF = {}
for i, (key, _, tags) in enumerate(STYLES):
    for t in tags:
        STYLE_OF.setdefault(t, i)

MECH = {  # tag -> label in Portuguese (mechanic chips)
    'Turn-Based Combat': 'Combate por turnos', 'Turn-Based': 'Por turnos', 'Real-Time': 'Tempo real',
    'Open World': 'Mundo aberto', 'Crafting': 'Crafting', 'Base Building': 'Construção de base',
    'Deckbuilding': 'Deckbuilding', 'Procedural Generation': 'Geração procedural', 'Permadeath': 'Morte permanente',
    'Stealth': 'Furtividade', 'Exploration': 'Exploração', 'Choices Matter': 'Escolhas importam',
    'Multiple Endings': 'Vários finais', 'Character Customization': 'Personalização', 'Loot': 'Loot',
    'Co-op': 'Co-op', 'Online Co-Op': 'Co-op online', 'Local Co-Op': 'Co-op local', 'PvP': 'PvP',
    'Local Multiplayer': 'Multiplayer local', 'Singleplayer': 'Single-player', 'Physics': 'Física',
    'Resource Management': 'Gestão de recursos', 'Hack and Slash': 'Hack and slash', 'Parkour': 'Parkour',
    'Bullet Time': 'Bullet time', 'Time Manipulation': 'Manipular o tempo', 'Puzzle': 'Puzzles',
    'Tactical': 'Tático', 'Difficult': 'Difícil', 'Grid-Based Movement': 'Movimento em grade',
    'Hex Grid': 'Grade hexagonal', 'Dungeon Crawler': 'Masmorras', 'Combat': 'Combate',
    'Driving': 'Direção', 'Building': 'Construção', 'Automation': 'Automação', 'Sandbox': 'Sandbox',
    'Survival': 'Sobrevivência', 'Investigation': 'Investigação', 'Narration': 'Narração',
    'Platformer': 'Plataforma', 'Shooter': 'Tiro', 'Card Game': 'Cartas', 'Rhythm': 'Ritmo',
    'Level Editor': 'Editor de fases', 'Replay Value': 'Rejogável', 'Short': 'Curto',
    'Nonlinear': 'Não linear', 'Linear': 'Linear', 'Fast-Paced': 'Ritmo rápido', 'Relaxing': 'Relaxante',
    'Mod': 'Mods', 'Moddable': 'Modável', 'Class-Based': 'Classes', 'Base-Building': 'Construção de base',
    'Party-Based RPG': 'Grupo de heróis', 'Roguelike': 'Roguelike', 'Roguelite': 'Roguelite',
    'Metroidvania': 'Metroidvania', 'Souls-like': 'Soulslike', 'Horror': 'Terror', 'Story Rich': 'História forte',
}
SETTING = {'Sci-fi': 'Ficção científica', 'Fantasy': 'Fantasia', 'Dark Fantasy': 'Fantasia sombria', 'Cyberpunk': 'Cyberpunk',
           'Post-apocalyptic': 'Pós-apocalíptico', 'Historical': 'Histórico', 'Medieval': 'Medieval', 'Space': 'Espaço',
           'Anime': 'Anime', 'Pixel Graphics': 'Pixel art', 'Retro': 'Retrô', 'Zombies': 'Zumbis', 'World War II': '2ª Guerra',
           'Lovecraftian': 'Lovecraft', 'Western': 'Faroeste', 'Steampunk': 'Steampunk', 'Noir': 'Noir', 'Military': 'Militar',
           'Cute': 'Fofo', 'Dark': 'Sombrio', 'Comedy': 'Comédia', 'Atmospheric': 'Atmosférico', 'Hand-drawn': 'Desenhado à mão'}


def style_for(tags):
    best = None
    for rank, t in enumerate(tags[:12]):
        if t in STYLE_OF:
            # earlier tags count more; specific styles (lower index) win close ties
            score = rank * 3 + STYLE_OF[t] * 0.5
            if best is None or score < best[0]:
                best = (score, STYLE_OF[t])
    return best[1] if best else len(STYLES) - 1


def main():
    lib = json.load(open(os.path.join(D, 'library.json'), encoding='utf-8'))
    hl = json.load(open(os.path.join(D, 'hltb.json'), encoding='utf-8'))
    rows = []
    for g in lib:
        h = hl.get(str(g['id'])) or {}
        if h.get('sim', 1) < MIN_SIM:  # doubtful match from an older run
            h = {}
        mp_only = 'Massively Multiplayer' in g['tags'][:8] or ('Multiplayer' in g['tags'][:4] and 'Singleplayer' not in g['tags'])
        rows.append({
            'i': g['id'], 'n': g['name'], 's': style_for(g['tags']),
            'm': [MECH[t] for t in g['tags'] if t in MECH][:6],
            'w': [SETTING[t] for t in g['tags'] if t in SETTING][:3],
            'mc': g['mc'], 'st': g['steam_pct'], 'y': g['year'],
            'h': h.get('main'), 'hp': h.get('plus'), 'hf': h.get('full'),
            'mp': 1 if mp_only else 0,
            'p': round(g['played_min'] / 60, 1) if g['played_min'] else 0,
        })
    os.makedirs(os.path.join(ROOT, 'site'), exist_ok=True)
    meta = {'styles': [[k, n] for k, n, _ in STYLES], 'updated': __import__('time').strftime('%d/%m/%Y'), 'games': rows}
    with open(os.path.join(ROOT, 'site', 'games.json'), 'w', encoding='utf-8') as f:
        json.dump(meta, f, ensure_ascii=False, separators=(',', ':'))
    both = sum(1 for r in rows if r['mc'] and r['h'])
    print(len(rows), 'games;', sum(1 for r in rows if r['h']), 'with time;', both, 'with time+MC')
    from collections import Counter
    print(Counter(STYLES[r['s']][1] for r in rows).most_common())


if __name__ == '__main__':
    main()
