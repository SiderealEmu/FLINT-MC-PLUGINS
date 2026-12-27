#!/usr/bin/env python3
"""Pictures of Wilderkin's items (plugins/wilderkin/assets/items/), all drawn here.

    python3 tools/wilderkin/items.py [preview.png]
"""
import os, sys

from PIL import Image

from kit import ramp

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../plugins/wilderkin/assets/items')

# A letter for each colour; each picture may have more of its own.
BASE = {
    'k': '1d1512', 'd': '3e2817', 'b': '6b4526', 'm': '94683b', 'l': 'bd9058', 'h': 'dcb981',  # wood
    'K': '26262b', 'g': '55565e', 'G': '8b8d97', 'w': 'c6c9d0', 'W': 'f4f5f7',  # grey to white
}

ART = {}


def art(name, rows, **own):
    rows = [r for r in rows.strip('\n').split('\n')]
    assert len(rows) <= 16 and all(len(r) <= 16 for r in rows), (name, len(rows), [len(r) for r in rows])
    ART[name] = (rows, {**BASE, **own})


art('treat', '''


......kkkk
....kkhhhmkk
...khhlhmhlmk
..khlmhhlhhlmk
..khhhrhhmhhlk
.kmhlhhhhhrhmk
.klhhmhhlhhhlk
.kmlrhhhhhmhbk
..kmhhlhrhlmk
..kbmlhhhlmbk
...kkbmmmbkk
.....kkkkk
''', r='b5343c')
art('brush', '''

..........kkkk
.........kmhhlk
........kmhlmbk
.......kmhlmbk
......kmhlmbkGk
.....kmhlmbkGwGk
....kmhlmbkGwGk
...kmhlmbkGwGk
...klhmbkGwGk
...kmmbkGwGk
..kbmkkkwGk
.kbmk..kkk
kbmk
kdk
.k
''')
art('whistle', '''


......kkkk
.....kgssgk
....kg....sk
....ks.....gk
.....kckkkk.gk
....kcoccccckk
...kcoccccccyk
..kcockkckkkk
..kcckKKkck
..kcckKKkck
..kbccckccbk
...kbccccbk
....kkkkkk
''', c='c9764a', o='f0b088', b='8a4526', y='e39468', s='d8d2c4')
BASK = '''

.....kkkkkk
....kmhhhhmk
...kmk....kmk
..kmk......kmk
..kmk......kmk
{0}
{1}
.khlhlhlhlhlhlk
.kmdmdmdmdmdmdk
..khlhlhlhlhlk
..kdmdmdmdmdmk
...khlhlhlhlk
...kbbbbbbbbk
....kkkkkkkk
'''
art('basket', BASK.format('.kkkkkkkkkkkkkk', '.kddddddddddddk'))
art('basket_full', BASK.format('.kkffkkkkffkkk', '.kffeffffeffdk').replace('..kmk......kmk\n.kkff', '..kmkff..ffkmk\n.kkff'), f='c46a32', e='1d1512')
art('notes', '''

..kkkkkkkkkk
.kghhhhhhhhgk
.kGHHHHHHHHck
.kGHppHHHHHck
.kGHppHHllHck
.kGHHHHHllHck
.kGHHHppHHHck
.kGHHHppHHHck
.kGHllHHHHHck
.kGHllHppHHck
.kGHHHHppHHck
.kGHHHHHHHHck
.kgmmmmmmmmgk
..kkkkkkkkkk
''', g='3d5a2c', G='54783b', H='7da055', h='9cc26c', c='3d5a2c', p='f1e7d2', l='f1e7d2', m='2d4420')
MEAT = '''


.........kkk
.......kkaaak
.....kkaacabk
....kaaccabbk
...kaacabaabk
..kaacaabaak
..kacaabaabk
.kaaabaaabk
.kabaaaabk
.kbbaabbk
..kbbbbk
...kkkk
'''
art('venison', MEAT, a='a8323a', b='7a1d28', c='e08a84')
art('cooked_venison', MEAT, a='8a4a22', b='5f2f14', c='c98544')
art('antler', '''

.kk........kk
.khk..kk..khk
.kmhk.khkkhk
..kmhkkmhhk
...kmhhkmhk
....kmhhhk
.kkk.kmhhk
.khhkkkmhk
..kmhhhhhk
...kkkmhhk
......kmhk
......kmhk
.......kmhk
.......kbmk
........kk
''')
art('quill', '''
.............kk
............kwk
...........kWwk
..........kWwk
.........kGWk
........kGwk
.......kKGk
......kwKk
.....kWwk
....kGWk
...kKGk
..kKKk
..kKk
.kKk
.kk
''')
art('soft_fur', '''


....kk..kkk
...khhkkhhhk
..khlhhhlhhhk
.khhhlhhhhlhk
.klhhhhlhhhhmk
.khhlhhhhhlhlk
..klhhhlhhhhmk
.khhhlhhhlhlk
.kmlhhhhhhhmk
..kmlhlhhlmk
...kmmkkmmk
....kk..kk
''')
FEATHER = '''
............kkk
..........kkaak
........kkabbak
.......kaabscak
......kabbsccak
.....kabbsccak
....kaabsccakk
....kabsccaak
...kabsccaak
...kasccaakk
...ksccaak
..ksccakk
..kskkk
.ksk
.kk
'''
art('plume', FEATHER, a='d8dce2', b='ffffff', c='b8bdc8', s='8b8d97')
art('griffin_plume', FEATHER, a='a4722c', b='f1e7d2', c='d19c4d', s='6b4419')
art('phoenix_plume', FEATHER, a='e85c10', b='ffd24d', c='ff9a26', s='fff7b8', k='5a1206')
art('peacock_plume', '''
.........kkkk
.......kkggggk
......kgggeeggk
......kggebbegk
.....kggebBBbegk
.....kggebBBbek
......kggebbek
......kgsgeegk
.....kgsgggkk
.....ksggkk
....kskgk
....ksk
...ksk
..ksk
..kk
''', g='2f8a4a', e='c9a227', b='1d5a8e', B='7dd0ec', s='9cc26c')
art('unicorn_hair', '''

.....kkkk
...kkppbbkk
..kppbbkkvvk
.kpbbkk..kvvk
.kpbk....kvwk
.kbbk....kwwk
.kbvkk..kwpk
..kvvwkkpppk
...kvwwppbk
....kkppbbvk
......kbbvvk
.......kvvwk
........kwwk
.........kk
''', p='f277ac', b='7dbfec', v='b968f0', w='fbeaff')
art('truffle', '''



.....kkkkk
...kkbmbbbkk
..kbmbbdbmbdk
..kbbdbmbbbdk
.kbmbbbbdbbbdk
.kbbbdbbbbmbdk
.kbdbbmbbdbbdk
..kbbbbbbbbdk
..kddbdbbdddk
...kkdddddkk
.....kkkkk
''', b='4a3a30', m='6e5a4c', d='2c211b')
art('truffle_omelette', '''



...kkkkkkkkk
..kyyoyyyyyyk
.kyytyyoyytyyk
.kyyyyytyyyyyk
kkkkkkkkkkkkkkk
kmhhhhhhhhhhhmk
.kmhhhhhhhhhmk
.kbmmhhhhhmmbk
..kbbmmmmmbbk
...kkbbbbbkk
.....kkkkk
''', y='f4cf52', o='ffe58a', t='3a2c24')
art('ostrich_egg', '''

......kkkk
....kkWWWWkk
...kWWWWWWcck
...kWWWcWWWck
..kWWWWWWWWcck
..kWWcWWWWWWck
..kWWWWWWcWWck
..kWWWWWWWWcck
..kcWWWcWWWcck
..kcWWWWWWccdk
...kcWWWWccdk
...kkcccccdkk
.....kkkkkk
''', W='f6eeda', c='dccfae', d='b8a680', k='6b5a3c')


def bottle(a, b, c):
    return '''

......kkkk
......kbmk
.....kkkkkk
......kWwk
......kWwk
.....kW..wk
....kWccccwk
...kWcaabbbwk
...kWaabbbbwk
...kWaabbbbwk
...kwabbbbbwk
....kwbbbbwk
.....kkkkkk
''', dict(a=a, b=b, c=c)


for n, c in (('venom', ('d8e85a', 'a3b52c', 'eef7a0')), ('antidote', ('8fe0a0', '4fae6a', 'd4ffdc')), ('clear_draught', ('e6f4ff', 'b4d8f6', 'ffffff'))):
    rows, own = bottle(*c)
    art(n, rows, **own)

# The tabs of the field notes.
art('icon_paw', '''


....kk....kk
...kmmk..kmmk
...kmmk..kmmk
.kk.kk.kk.kk.kk
kmmk..kmmk..kmmk
kmmk.kmmmmk.kmmk
.kk.kmmmmmmk.kk
...kmmmmmmmmk
...kmmmmmmmmk
...kmmmkkmmmk
....kkk..kkk
''', m='dcb981')
art('icon_tree', '''

......kkkk
....kkLLLLkk
...kLLLGLLGLk
..kLLGLLLLLLLk
..kLLLLLGLLGLk
..kGLLGLLLLLLk
..kGGLLLLGLGGk
...kGGGGGGGGk
....kkkbmkkk
......kbmk
......kbmk
.....kbbmmk
.....kkkkkk
''', L='71ad47', G='4f8a34')
art('icon_sun', '''
.......yy
..y....yy....y
...y........y
.....kkkkkk
....kYYYYyyk
...kYYYYYyyyk
...kYYYYyyyyk
yy.kYYYyyyyok.yy
yy.kYYyyyyook.yy
...kyyyyyoook
...kyyyyooook
....kyyooook
.....kkkkkk
...y........y
..y....yy....y
.......yy
''', y='ffd24d', Y='fff7b8', o='ff9a26')
art('icon_snow', '''
.......ww
....w..ww..w
.....w.ww.w
......wwww
..w....ww....w
...w...ww...w
.wwwww.ww.wwwww
...wwwwwwwwww
...wwwwwwwwww
.wwwww.ww.wwwww
...w...ww...w
..w....ww....w
......wwww
.....w.ww.w
....w..ww..w
.......ww
''', w='c0e6fb')
art('icon_bird', '''


.........kkkk
........kbBBbk
........kBkBBkk
...k....kBBBByyk
..kBk..kBBBBkkk
..kbBkkBBBBBk
..kbbBBBBBWWk
...kbbBBBBWWk
...kkbbBBWWWk
.....kbbWWWk
......kkkkk
.......y.y
......yy.yy
''', B='4e9ed8', b='1d5a8e', y='e89a26')
art('icon_horn', '''

............kk
..........kkyk
.........kyYk
........kyYok
.......kYYok
......kyYok
.....kyYyk
....kyYok
....kYyok
...kppkkk
..kpPPpk
.kpPPPPpk
.kpPkPPPk
..kppPPk
...kkkk
''', y='ffd24d', Y='fff7b8', o='c08319', p='c9d1db', P='fbfdff')


def draw(name):
    rows, colours = ART[name]
    im = Image.new('RGBA', (16, 16))
    for y, row in enumerate(rows):
        for x, c in enumerate(row):
            if c != '.' and c != ' ':
                im.putpixel((x, y), tuple(int(colours[c][i:i + 2], 16) for i in (0, 2, 4)) + (255,))
    return im


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for n in ART:
        draw(n).save(f'{OUT}/{n}.png')
    if len(sys.argv) > 1:
        sheet = Image.new('RGB', (9 * 104, (len(ART) + 8) // 9 * 104), (110, 120, 130))
        for i, n in enumerate(ART):
            im = draw(n).resize((96, 96), 0)
            sheet.paste(im, (i % 9 * 104 + 4, i // 9 * 104 + 4), im)
        sheet.save(sys.argv[1])
    print(len(ART), 'pictures')
