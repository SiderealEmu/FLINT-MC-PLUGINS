#!/usr/bin/env python3
"""Draws the people of Byways, with the painter of Saga's (tools/saga/gen.py).

    python3 tools/byways/gen.py            writes plugins/byways/assets/skins/*.png
    python3 tools/byways/gen.py <sheet>    and all of them from the front in one picture
"""
import importlib.util, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('saga_gen', os.path.join(HERE, '../saga/gen.py'))
gen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gen)
gen.ROOT = os.path.join(HERE, '../../plugins/byways')
from PIL import Image

TAN, PALE, BROWN, DEEP, ROSY = gen.TAN, gen.PALE, gen.BROWN, gen.DEEP, gen.ROSY
BLACK, GREY, WHITE, GINGER, STRAW, AUBURN = (38, 32, 34), (150, 146, 144), (222, 218, 212), (190, 96, 44), (214, 178, 104), (112, 60, 40)
ALL = {}


def P(name, *a, **k):
    ALL[name] = gen.person(name, *a, **k)


def people():
    # On the way.
    P('pell', TAN, AUBURN, (84, 110, 90), (196, 176, 132), (86, 74, 62), (72, 50, 38), coat=(60, 96, 120), belt=(86, 58, 38), hat=(60, 96, 120))
    P('ada', DEEP, BLACK, (88, 64, 46), (226, 212, 186), (74, 62, 84), (56, 42, 36), style='long', scarf=(196, 40, 42), coat=(84, 78, 92))
    P('bram', ROSY, (120, 84, 50), (92, 104, 116), (170, 150, 108), (92, 76, 58), (66, 50, 38), beard=(128, 90, 54), sleeves=False, apron=(126, 92, 58))
    P('sorrel', BROWN, (92, 48, 32), (86, 104, 62), (182, 112, 66), (72, 62, 54), (54, 40, 32), style='braid', belt=(60, 44, 34), gloves=(86, 62, 44), hat=(108, 76, 48))
    P('dot', PALE, STRAW, (92, 146, 176), (222, 128, 138), (222, 128, 138), (112, 70, 54), style='braid', scarf=(246, 226, 150))
    P('pim', PALE, STRAW, (92, 146, 176), (98, 142, 108), (104, 84, 62), (92, 64, 46), belt=(72, 52, 40))
    P('pims_mother', ROSY, (188, 148, 84), (92, 136, 166), (120, 146, 160), (92, 88, 104), (72, 54, 42), style='bun', apron=(236, 230, 214))
    P('guard', TAN, (70, 58, 50), (70, 78, 90), (122, 128, 138), (72, 76, 86), (44, 42, 46), beard=(76, 62, 52), coat=(124, 40, 44), belt=(52, 42, 38), gloves=(96, 100, 110), hat=(142, 148, 158), trim=(206, 172, 82))
    P('joss', PALE, (58, 46, 40), (104, 120, 84), (164, 152, 130), (110, 100, 84), (84, 70, 56), beard=(66, 52, 44))
    P('linnea', BROWN, (34, 30, 32), (74, 60, 44), (214, 204, 180), (78, 92, 74), (64, 48, 36), style='curls', coat=(92, 118, 88), glasses=(206, 170, 80), belt=(96, 66, 42), scarf=(222, 168, 70))
    P('glazier_a', ROSY, GINGER, (96, 128, 108), (214, 220, 224), (74, 92, 112), (52, 44, 42), apron=(112, 130, 146), gloves=(196, 160, 96))
    P('glazier_b', DEEP, BLACK, (72, 56, 46), (214, 220, 224), (74, 92, 112), (52, 44, 42), style='thin', beard=BLACK, apron=(112, 130, 146), gloves=(196, 160, 96))
    P('fenwick', PALE, (52, 40, 44), (72, 142, 96), (236, 230, 216), (62, 54, 72), (34, 30, 34), beard=(56, 42, 46), coat=(112, 52, 122), hat=(52, 40, 62), trim=(226, 184, 72), scarf=(76, 168, 112))
    P('harl', TAN, GREY, (96, 90, 74), (164, 78, 58), (72, 88, 116), (66, 50, 38), style='thin', beard=(168, 162, 156), old=True, hat=(196, 168, 100))
    P('garl', TAN, GREY, (96, 90, 74), (84, 124, 84), (72, 88, 116), (66, 50, 38), style='thin', beard=(168, 162, 156), old=True, hat=(196, 168, 100))
    # At play.
    P('farmhand', ROSY, (150, 104, 60), (88, 116, 140), (206, 186, 142), (76, 92, 122), (78, 56, 40), style='curls', apron=(76, 92, 122), hat=(220, 194, 118), sleeves=False)
    P('quill', PALE, (92, 72, 60), (150, 120, 60), (52, 50, 58), (52, 50, 58), (34, 32, 36), coat=(48, 104, 98), gloves=(236, 232, 224), hat=(38, 38, 44), trim=(206, 172, 82))
    P('tam', DEEP, (30, 26, 28), (92, 66, 44), (236, 196, 72), (88, 84, 92), (196, 62, 50), scarf=(214, 72, 56))
    P('ysolde', TAN, (206, 202, 198), (96, 116, 140), (70, 72, 92), (52, 52, 66), (38, 36, 42), style='braid', coat=(62, 68, 106), belt=(150, 116, 62), gloves=(66, 56, 52), trim=(192, 198, 210))
    P('ambrose', ROSY, (168, 120, 66), (88, 104, 84), (214, 176, 84), (118, 66, 52), (68, 48, 38), beard=(172, 124, 70), coat=(150, 56, 52), belt=(74, 52, 40), hat=(150, 56, 52), trim=(226, 190, 88))
    # In trouble.
    P('otto', PALE, STRAW, (100, 130, 150), (122, 138, 92), (108, 92, 70), (222, 184, 154), style='thin', glasses=(110, 104, 100), belt=(82, 60, 42))
    P('magpie', PALE, (28, 28, 36), (84, 130, 128), (232, 232, 232), (34, 34, 42), (26, 26, 30), style='long', coat=(32, 34, 44), belt=(96, 100, 112), gloves=(28, 28, 34), scarf=(232, 232, 232))
    P('robber_a', TAN, (74, 58, 46), (70, 60, 50), (104, 92, 74), (70, 64, 56), (46, 38, 32), beard=(80, 62, 50), hood=(76, 82, 62), belt=(58, 42, 32), gloves=(58, 48, 40))
    P('robber_b', ROSY, GINGER, (92, 120, 92), (122, 104, 80), (84, 74, 62), (56, 44, 36), style='curls', scarf=(92, 98, 72), belt=(58, 42, 32))
    P('odo', PALE, (196, 172, 128), (104, 128, 152), (168, 174, 184), (140, 146, 156), (104, 108, 118), style='thin', beard=(200, 176, 132), old=True, belt=(84, 60, 42), scarf=(60, 86, 150), gloves=(150, 156, 166))
    P('giant', (196, 158, 128), (104, 72, 46), (96, 88, 62), (116, 96, 66), (88, 72, 54), (196, 158, 128), style='curls', beard=(112, 78, 50), belt=(66, 48, 34), sleeves=False)
    P('wick', PALE, (104, 72, 50), (96, 138, 96), (142, 118, 84), (92, 82, 70), (74, 58, 46), hat=(92, 84, 76), scarf=(150, 82, 62))
    # After dark.
    P('elsbeth', (212, 222, 230), (188, 190, 200), (150, 176, 204), (228, 232, 240), (222, 228, 238), (206, 214, 228), style='long', brow=(168, 174, 188), belt=(196, 206, 222))
    P('tolliver', TAN, (178, 172, 166), (108, 96, 76), (98, 78, 60), (72, 62, 52), (52, 42, 36), style='thin', beard=(186, 180, 174), old=True, coat=(94, 74, 52), hat=(84, 62, 44), gloves=(74, 58, 44))
    for n, (name, cloth) in enumerate([('hood_a', (74, 52, 96)), ('hood_b', (34, 34, 42)), ('hood_c', (42, 62, 104))]):
        k = ALL[name] = gen.faceless(name, cloth, gen.shade(cloth, .7))
        k.all('head', (18, 16, 24), .05)
        eye = [(246, 214, 110), (170, 240, 220), (246, 160, 110)][n]
        k.front('head', 2, 4, 1, 1, eye, 0), k.front('head', 5, 4, 1, 1, eye, 0)
        for a in gen.ARMS:
            k.ring(a, 9, 12, (30, 28, 36))
        k.save()
    P('bearer', (178, 180, 186), None, (40, 40, 46), (42, 42, 50), (34, 34, 40), (24, 24, 28), coat=(38, 38, 46), hat=(28, 28, 34), gloves=(210, 210, 214), brow=(84, 86, 94))
    # Odd ones.
    straw = (212, 178, 92)
    P('scarecrow', straw, None, (40, 30, 24), (122, 84, 62), (82, 92, 116), straw, gloves=straw, belt=(150, 120, 60), scarf=(150, 52, 46), brow=(120, 92, 42))
    P('swan_a', PALE, STRAW, (92, 124, 156), (240, 238, 232), (238, 236, 230), (214, 178, 72), coat=(236, 234, 228), hat=(222, 186, 78), trim=(222, 186, 78), belt=(222, 186, 78), gloves=(236, 234, 228))
    P('swan_b', DEEP, BLACK, (84, 62, 46), (240, 238, 232), (238, 236, 230), (214, 178, 72), style='bun', coat=(236, 234, 228), hat=(222, 186, 78), trim=(222, 186, 78), belt=(222, 186, 78), gloves=(236, 234, 228))
    P('beeman', ROSY, (166, 160, 152), (104, 126, 140), (240, 234, 216), (232, 226, 206), (92, 74, 54), style='thin', gloves=(222, 190, 110), belt=(120, 92, 60), glasses=(90, 84, 80), old=True)
    # Out in the wild.
    P('merrin', BROWN, (58, 74, 48), (150, 176, 96), (102, 128, 78), (86, 72, 54), BROWN, style='long', scarf=(206, 150, 76), belt=(110, 82, 52), sleeves=False)
    P('hester', TAN, GINGER, (92, 126, 96), (206, 186, 150), (104, 84, 62), (62, 48, 38), style='bun', belt=(70, 50, 38), gloves=(110, 84, 58), hat=(142, 116, 74), scarf=(82, 120, 138))
    P('bart', ROSY, (206, 200, 192), (92, 132, 158), (232, 196, 76), (92, 104, 92), (58, 74, 62), style='thin', beard=(214, 208, 200), old=True, coat=(222, 184, 60), hat=(222, 184, 60))
    P('cuthbert', (226, 138, 112), (120, 92, 66), (92, 120, 140), (226, 138, 112), (92, 156, 176), (226, 138, 112), style='thin', glasses=(28, 28, 32), belt=(236, 232, 222))
    P('knocker', (166, 158, 148), WHITE, (240, 190, 90), (112, 96, 74), (84, 76, 66), (58, 50, 46), style='thin', beard=(226, 222, 214), old=True, belt=(150, 110, 60), hat=(222, 178, 70), sleeves=False)
    P('renske', TAN, (86, 40, 40), (106, 140, 98), (150, 66, 58), (62, 52, 58), (46, 36, 36), style='long', coat=(74, 52, 60), hat=(52, 40, 46), belt=(190, 148, 70), trim=(190, 148, 70))
    # Those who come after somebody, and those who come back.
    P('customer_a', ROSY, WHITE, (104, 110, 124), (132, 92, 132), (104, 74, 108), (64, 50, 46), style='bun', old=True, apron=(230, 224, 210))
    P('customer_b', PALE, (92, 132, 66), (110, 96, 72), (176, 160, 124), (94, 82, 68), (66, 52, 42), style='curls', belt=(84, 62, 44))
    P('customer_c', TAN, (110, 90, 70), (84, 74, 60), (230, 226, 216), (196, 188, 172), (92, 78, 62), beard=(120, 98, 76), apron=(240, 236, 226), sleeves=False)
    P('magpie_farm', PALE, (28, 28, 36), (84, 130, 128), (150, 172, 116), (92, 76, 60), (72, 54, 40), style='braid', apron=(120, 146, 88), hat=(222, 194, 118), gloves=(146, 110, 74))
    P('joss_baker', PALE, (58, 46, 40), (104, 120, 84), (238, 234, 224), (128, 116, 98), (84, 66, 52), apron=(246, 242, 234), hat=(244, 240, 232))

    # What the other plugins bring: the galleon's crew, the sunken street, the End.
    ghost = lambda name, cloth, hair, **k: P(name, (186, 214, 210), hair, (128, 232, 222), cloth, gen.shade(cloth, .8), (92, 118, 122), brow=(126, 152, 152), **k)
    ghost('crail', (104, 140, 148), (158, 184, 182), beard=(166, 192, 190), coat=(70, 104, 116), hat=(58, 88, 100), trim=(196, 204, 150), belt=(58, 84, 92), old=True)
    ghost('sailor_a', (150, 180, 178), (96, 128, 130), style='thin', scarf=(108, 146, 152), belt=(80, 108, 112), sleeves=False)
    ghost('sailor_b', (134, 170, 178), (170, 196, 178), style='curls', belt=(80, 108, 112), hat=(96, 132, 142))
    ghost('sailor_c', (168, 194, 188), (98, 126, 124), beard=(104, 134, 132), apron=(196, 216, 208))
    ghost('ina', (120, 160, 152), (148, 178, 174), style='bun', apron=(188, 212, 202), old=True)
    P('ilvane', (196, 186, 214), (232, 232, 242), (214, 190, 252), (62, 54, 98), (48, 42, 78), (36, 32, 58), style='long', coat=(74, 62, 118), trim=(230, 214, 150), glasses=(222, 200, 128), belt=(230, 214, 150), brow=(160, 150, 184))
    # At the inn, in the maze, in the village, at the fair, by the sea.
    P('barnaby', ROSY, WHITE, (94, 122, 144), (142, 92, 58), (88, 78, 66), (64, 50, 40), style='thin', beard=(228, 224, 216), old=True, belt=(70, 50, 36), scarf=(176, 62, 52))
    P('listener', BROWN, BLACK, (92, 68, 48), (92, 124, 112), (74, 66, 80), (58, 44, 38), style='bun', apron=(206, 190, 158))
    P('percy', PALE, GINGER, (92, 124, 92), (196, 180, 148), (112, 108, 88), (78, 60, 46), beard=(196, 104, 52), belt=(92, 66, 44), scarf=(94, 138, 84))
    P('crier', ROSY, (92, 70, 56), (76, 88, 104), (240, 236, 226), (46, 54, 86), (32, 30, 36), beard=(96, 74, 60), coat=(168, 40, 46), hat=(44, 40, 50), trim=(230, 190, 84), belt=(44, 40, 46), gloves=(240, 236, 228))
    P('fortune', TAN, (52, 38, 44), (84, 146, 128), (124, 48, 94), (72, 40, 92), (50, 36, 46), style='curls', scarf=(228, 178, 76), belt=(228, 178, 76), hat=(92, 52, 122), trim=(228, 178, 76))
    P('philippa', PALE, AUBURN, (88, 126, 104), (238, 214, 120), (92, 122, 142), (86, 62, 46), style='bun', apron=(244, 238, 222), belt=(150, 104, 66))
    # Of a trade.
    P('tilda', DEEP, (44, 34, 32), (96, 70, 50), (188, 112, 62), (92, 82, 72), (52, 44, 42), style='curls', apron=(132, 98, 66), glasses=(214, 150, 78), gloves=(74, 60, 52), brow=DEEP)
    P('oren', TAN, WHITE, (72, 64, 58), (206, 196, 172), (94, 84, 70), (62, 50, 40), style='thin', beard=(230, 226, 220), old=True, belt=(38, 34, 38), sleeves=False)
    P('harrow', BROWN, (48, 36, 32), (150, 176, 160), (92, 74, 56), (66, 58, 54), (44, 36, 32), style='braid', coat=(62, 72, 56), hood=(62, 72, 56), belt=(120, 84, 50), gloves=(76, 56, 42))
    P('nameless', PALE, (172, 164, 152), (142, 152, 162), (184, 182, 176), (150, 148, 144), (118, 114, 110), style='curls')
    P('nemony', TAN, (70, 54, 48), (92, 136, 152), (232, 226, 212), (44, 56, 84), (30, 30, 38), beard=(82, 64, 56), coat=(40, 56, 92), hat=(240, 238, 230), trim=(222, 184, 84), gloves=(236, 232, 224))
    P('loft', ROSY, (150, 118, 80), (86, 116, 142), (222, 214, 196), (112, 92, 70), (70, 52, 40), beard=(158, 126, 88), coat=(140, 104, 66), glasses=(104, 82, 62), scarf=(214, 66, 60))
    P('edwin', PALE, (104, 82, 62), (92, 104, 96), (238, 236, 230), (82, 84, 96), (44, 40, 42), style='thin', coat=(108, 112, 124), scarf=(92, 128, 104), glasses=(70, 66, 66))
    # With the plugins that came later.
    P('marrow', ROSY, GREY, (92, 116, 92), (164, 92, 74), (92, 84, 96), (66, 82, 60), style='bun', old=True, apron=(226, 218, 196), hat=(214, 186, 112), gloves=(120, 96, 66))
    P('bettina', BROWN, BLACK, (96, 66, 44), (232, 214, 186), (128, 58, 52), (62, 44, 38), style='curls', apron=(186, 62, 52), scarf=(236, 188, 84), sleeves=False)
    P('nell', ROSY, GINGER, (92, 132, 108), (72, 122, 156), (72, 74, 98), (104, 62, 48), style='braid', scarf=(226, 82, 70), hat=(226, 82, 70), gloves=(226, 82, 70), coat=(72, 122, 156))
    P('otis', DEEP, BLACK, (84, 62, 46), (196, 152, 64), (84, 74, 66), (72, 52, 42), scarf=(88, 150, 108), hat=(88, 150, 108), gloves=(88, 150, 108), coat=(196, 152, 64))
    P('wren', TAN, (120, 74, 44), (104, 92, 58), (188, 98, 48), (112, 84, 60), (76, 54, 40), style='long', scarf=(222, 164, 62), coat=(150, 80, 48))
    P('rolf', PALE, (150, 128, 96), (104, 122, 134), (204, 198, 184), (140, 146, 156), PALE, style='curls', beard=(158, 136, 104))
    P('ebbo', ROSY, WHITE, (108, 120, 132), (112, 126, 96), (92, 78, 62), (62, 50, 40), style='thin', old=True, belt=(80, 58, 42), scarf=(150, 116, 70))
    P('duckworth', PALE, GREY, (92, 122, 142), (150, 178, 162), (112, 132, 122), (76, 66, 58), style='bun', old=True, glasses=(190, 160, 82), coat=(112, 142, 128), hat=(236, 208, 96))
    P('pomeroy', ROSY, WHITE, (110, 104, 134), (206, 150, 176), (150, 104, 134), (92, 60, 76), style='bun', old=True, coat=(186, 122, 154), hat=(150, 92, 126), trim=(236, 214, 150), gloves=(240, 234, 228))
    P('fern', BROWN, (54, 40, 32), (110, 142, 86), (206, 198, 164), (102, 106, 72), (74, 60, 44), style='bun', coat=(108, 132, 78), glasses=(92, 80, 60), belt=(94, 68, 46), hat=(156, 148, 100))
    P('posy', DEEP, BLACK, (92, 66, 44), (240, 202, 92), (92, 150, 186), (206, 84, 74), style='braid', scarf=(92, 150, 186))
    P('plimm', PALE, WHITE, (96, 120, 150), (232, 228, 214), (76, 80, 96), (44, 42, 48), style='curls', beard=(228, 226, 220), old=True, coat=(84, 104, 140), glasses=(200, 170, 90), scarf=(150, 74, 82), trim=(200, 170, 90))
    P('lamp_a', TAN, (92, 66, 48), (104, 96, 70), (140, 116, 84), (82, 72, 62), (56, 44, 36), beard=(98, 72, 54), coat=(74, 84, 72), hat=(66, 74, 64), scarf=(204, 158, 74))
    P('lamp_b', PALE, AUBURN, (96, 126, 104), (170, 140, 112), (92, 76, 82), (60, 46, 42), style='long', coat=(104, 72, 82), hood=(104, 72, 82), scarf=(204, 158, 74))
    P('dorian', (206, 196, 192), (70, 66, 70), (104, 122, 142), (118, 126, 138), (82, 88, 100), (206, 196, 192), style='long', coat=(92, 102, 116), scarf=(78, 92, 116))
    P('signe', ROSY, STRAW, (92, 132, 156), (214, 206, 190), (92, 62, 52), (54, 42, 40), style='braid', apron=(196, 92, 52), gloves=(150, 74, 48), brow=(150, 110, 60), sleeves=False)
    P('barnabas', ROSY, BLACK, (84, 72, 60), (244, 238, 226), (42, 38, 52), (26, 24, 30), beard=(38, 30, 32), coat=(186, 42, 48), hat=(36, 32, 42), trim=(236, 194, 82), gloves=(240, 236, 228), belt=(236, 194, 82))
    P('ignaz', TAN, GREY, (104, 122, 138), (192, 172, 132), (96, 84, 72), (62, 48, 40), style='thin', beard=(172, 166, 158), old=True, belt=(70, 50, 38), hat=(128, 104, 76), scarf=(176, 84, 62))
    P('ignaz_sooty', (52, 48, 48), (34, 30, 30), (232, 232, 226), (62, 56, 50), (46, 42, 40), (32, 28, 28), style='curls', beard=(36, 32, 32), old=True, brow=(28, 26, 26))
    P('albrecht', PALE, WHITE, (150, 168, 184), (142, 78, 62), (84, 80, 88), (58, 46, 40), style='thin', beard=(230, 226, 218), old=True, coat=(108, 88, 66), belt=(66, 48, 36))
    P('ulf', ROSY, WHITE, (96, 124, 140), (78, 104, 134), (92, 82, 72), (58, 46, 40), beard=(222, 216, 206), old=True, coat=(74, 88, 108), hat=(92, 74, 58))
    P('gus', TAN, GREY, (244, 244, 240), (92, 98, 84), (74, 68, 66), (48, 40, 38), beard=(150, 146, 140), old=True, coat=(66, 62, 58), hat=(58, 52, 50), belt=(110, 84, 54))
    P('cleat', BROWN, (52, 40, 34), (98, 76, 52), (212, 150, 74), (76, 92, 116), (60, 46, 38), beard=(58, 44, 38), apron=(120, 88, 58), sleeves=False, gloves=(92, 68, 48))

def sheet(path):
    """Everybody from the front, four times their size."""
    k, wide = 5, 12
    out = Image.new('RGB', (wide * 18 * k, (len(ALL) + wide - 1) // wide * 34 * k), (118, 146, 92))
    for n, s in enumerate(ALL.values()):
        im = Image.new('RGBA', (18, 34), (0, 0, 0, 0))
        for boxes, grow in ((('head', 5, 1), ('body', 5, 9), ('rarm', 1, 9), ('larm', 13, 9), ('rleg', 5, 21), ('lleg', 9, 21)), 0), ((('hat', 5, 1), ('jacket', 5, 9), ('rsleeve', 1, 9), ('lsleeve', 13, 9), ('rpant', 5, 21), ('lpant', 9, 21)), 1):
            for box, x, y in boxes:
                u, v, w, h, d = gen.BOX[box]
                face = s.im.crop((u + d, v + d, u + d + w, v + d + h))
                im.alpha_composite(face, (x, y))
        big = im.resize((18 * k, 34 * k), Image.NEAREST)
        out.paste(big, (n % wide * 18 * k, n // wide * 34 * k), big)
    out.save(path)


if __name__ == '__main__':
    people()
    if len(sys.argv) > 1:
        sheet(sys.argv[1])
    print(len(ALL), 'people')
