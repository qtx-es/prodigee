"""What the library is made of: which files of which free collections, and how
each sound plays them. `build.py` does the work."""

VSCO, VCSL = 'sgossner/VSCO-2-CE', 'sgossner/VCSL'
KARO = 'sfzinstruments/karoryfer.'
RUSTY, JAZZ, METAL = KARO + 'big-rusty-drums', 'sfzinstruments/virtuosity_drums', 'sfzinstruments/DrumGizmo.MuldjordKit'
ZITHERS, STRUCK, SKINS = 'Chordophones/Zithers/', 'Idiophones/Struck Idiophones/', 'Membranophones/Struck Membranophones/'

CREDITS = {
    VSCO: ('VSCO 2 Community Edition', 'Versilian Studios', 'CC0 1.0'),
    VCSL: ('Versilian Community Sample Library', 'Versilian Studios and contributors', 'CC0 1.0'),
    RUSTY: ('Big Rusty Drums', 'Karoryfer Samples', 'CC0 1.0'),
    JAZZ: ('Virtuosity Drums', 'Versilian Studios and Karoryfer Samples', 'CC0 1.0'),
    METAL: ('MuldjordKit', 'Lars Muldjord for DrumGizmo', 'CC BY 4.0'),
    KARO + 'shinyguitar': ('Shinyguitar', 'Karoryfer Samples (D. Smolken)', 'CC0 1.0'),
    KARO + 'black-and-green-guitars': ('Black And Green Guitars', 'Karoryfer Samples (Brian Wood)', 'CC0 1.0'),
    KARO + 'black-and-blue-basses': ('Black And Blue Basses', 'Karoryfer Samples', 'CC0 1.0'),
    'sfzinstruments/dsmolken.double-bass': ('Double bass', 'D. Smolken', 'CC0 1.0'),
    'sfzinstruments/karoryfer-bigcat.cello': ('Cello', 'Karoryfer Samples and Bigcat Instruments', 'CC0 1.0'),
    'sfzinstruments/hungarian_zither': ('Hungarian Zither', 'SFZ Instruments', 'CC0 1.0'),
    'sfzinstruments/aliexpress-erhu': ('AliExpress Erhu', 'SFZ Instruments', 'CC0 1.0'),
    'sfzinstruments/jlearman.SteelDrum': ('jSteelDrum', 'Jeff Learman', 'Unlicense'),
    'sfzinstruments/SalamanderGrandPiano': ('Salamander Grand Piano V3', 'Alexander Holm', 'CC BY 3.0'),
    'sfzinstruments/jlearman.jRhodes3d': ('jRhodes3d', 'Jeff Learman', 'CC BY 4.0'),
    'freepats/guitar': ('Spanish Classical Guitar', 'FreePats project', 'CC0 1.0'),
    'freepats/accordion': ('Button Accordion HN', 'FreePats project (Jeff Stauffer, Piotr Barz, michael02022)', 'CC0 1.0'),
}
ARCHIVES = {
    'freepats/guitar': 'https://freepats.zenvoid.org/Guitar/SpanishClassicalGuitar/SpanishClassicalGuitar-SFZ+FLAC-20190618.7z',
    'freepats/accordion': 'https://github.com/freepats/button-accordion-HN/releases/download/2024-03-29/ButtonAccordionHN-SFZ+FLAC-20240329.7z',
}

# what each note of a kit is, when it does not say another thing
NAMES = {26: 'Hat open wide', 34: 'Anvil', 35: 'Kick 2', 36: 'Kick', 37: 'Side stick', 38: 'Snare', 39: 'Claps', 40: 'Rimshot', 41: 'Tom low', 42: 'Hat closed', 43: 'Tom low 2', 44: 'Hat pedal', 45: 'Tom mid', 46: 'Hat open', 47: 'Tom mid 2', 48: 'Tom high', 49: 'Crash', 50: 'Tom high 2', 51: 'Ride', 52: 'China', 53: 'Ride bell', 54: 'Tambourine', 56: 'Cowbell', 57: 'Crash 2', 58: 'Vibraslap', 59: 'Ride 2', 60: 'Bongo high', 61: 'Bongo low', 62: 'Conga high', 63: 'Conga', 64: 'Conga low', 67: 'Agogo high', 68: 'Agogo low', 69: 'Cabasa', 70: 'Shaker', 73: 'Guiro short', 74: 'Guiro long', 75: 'Claves', 80: 'Triangle mute', 81: 'Triangle', 82: 'Shaker back', 83: 'Sleigh bells', 84: 'Bell tree'}

N = r'(?P<n>[A-Ga-g](?:#|b)?-?\d)'
SOUNDS, MIXES = [], []


def tuned(key, title, group, about, repo, folder, name, *, layers=9, turns=1, step=1, seconds=3.0, loop=False, tune=True, mono=False, params='', octave=None, low=0, high=127, reach=7, soft=0):
    """`name` is a regular expression with the note `n`, and maybe the layer `l`
    and the take `r`. `soft` drops so many of the quietest layers."""
    SOUNDS.append(dict(kind='tuned', key=key, title=title, group=group, about=about, repo=repo, folder=folder, name=name.replace('NOTE', N), layers=layers, turns=turns, step=step, seconds=seconds, loop=loop, tune=tune, mono=mono, params=params, octave=octave, low=low, high=high, reach=reach, soft=soft))


def kit(key, title, about, pieces, params='', group='Drums', names={}):
    SOUNDS.append(dict(names={**NAMES, **names}, kind='kit', key=key, title=title, group=group, about=about, pieces=pieces, params=params))


def piece(keys, repo, mics, name, *, layers=4, turns=3, seconds=1.0, gain=0.0, pan=0.0, choke=0, soft=0, tune=0.0):
    """`mics`: folders whose files are recordings of the same hits, with the gain of each one."""
    return dict(keys=keys if isinstance(keys, list) else [keys], repo=repo, mics=mics, name=name, layers=layers, turns=turns, seconds=seconds, gain=gain, pan=pan, choke=choke, soft=soft, tune=tune)


def mix(key, title, group, about, parts, params=''):
    """Several sounds in one, each in its part of the keyboard."""
    MIXES.append(dict(key=key, title=title, group=group, about=about, parts=parts, params=params))


HELD = 'release=0.35 attack=0.01'
SHORT = 'release=0.6'
RINGS = 'release=0.5'

# ---- keys
tuned('grand', 'Concert Grand', 'Keys', 'a nine foot grand piano, close and wide, with four layers of touch', 'sfzinstruments/SalamanderGrandPiano', 'Samples', r'NOTEv(?P<l>4|8|11|15)\.flac', step=3, seconds=7.5, tune=False, params='release=0.28')
tuned('upright', 'Old Upright', 'Keys', 'an upright piano with character, for intimate or lo-fi parts', VCSL, ZITHERS + 'Upright Piano, Knight/Sustains', r'Player_vl(?P<l>\d)_rr1_NOTE\.wav', step=3, seconds=6.0, params='release=0.25')
tuned('tines', 'Tine Piano', 'Keys', 'an electric piano of hammers and tines from the seventies, from bell to bark', 'sfzinstruments/jlearman.jRhodes3d', 'jRhodes3d-mono', r'A_\d+__NOTE_(?P<l>\d)\.flac', seconds=7.0, tune=False, mono=True, params='release=0.15 spread=0.25')
tuned('harpsichord', 'Harpsichord', 'Keys', 'a French harpsichord: every key as loud', VCSL, ZITHERS + 'Harpsichord, French/Sustains', r'Harpsi2_Normal_NOTE_rr1_Main\.wav', seconds=4.5, params='release=0.12 vel=0.15')
tuned('church', 'Church Organ', 'Keys', 'a pipe organ with all its stops in its church', VCSL, 'Aerophones/Edge-blown Aerophones/Pipe Organ/Loud', r'Rode_Man3Open_NOTE\.wav', loop=True, seconds=5.0, params='release=0.9 vel=0')
tuned('chapel', 'Chapel Organ', 'Keys', 'the soft stops of a pipe organ', VCSL, 'Aerophones/Edge-blown Aerophones/Pipe Organ/Quiet', r'NT5_Man3Quiet_NOTE_rr1\.wav', loop=True, seconds=5.0, params='release=0.7 vel=0')
tuned('accordion', 'Button Accordion', 'Keys', 'a diatonic accordion', 'freepats/accordion', '', r'Button Accordion HN NOTE\.flac', loop=True, seconds=4.0, params='release=0.08 attack=0.01 vel=0.5')

# ---- guitars and basses
tuned('nylon', 'Nylon Guitar', 'Guitars', 'a Spanish guitar of nylon strings', 'freepats/guitar', '', r'NOTE\.flac', seconds=4.5, params='release=0.12 filter=lowpass_12 cutoff=4000 f_vel=2.5 f_kbd=0.4 reso=0.05')
tuned('archtop', 'Archtop Guitar', 'Guitars', 'a jazz guitar by the microphone, warm and woody, with three layers and two takes of each', KARO + 'shinyguitar', 'Samples/acoustic', r'NOTE_vl(?P<l>[1-4])_rr(?P<r>\d)_1\.wav', layers=3, turns=2, step=3, seconds=4.0, params='release=0.12')
tuned('electric', 'Electric Guitar', 'Guitars', 'a hollow electric guitar straight from its pickups: it asks for `amp` after it', KARO + 'black-and-green-guitars', 'Samples/green/ord', r'twang_NOTE_(?P<l>\w+)_rr(?P<r>\d)\.wav', layers=3, turns=2, step=3, seconds=4.5, mono=True, params='release=0.09')
tuned('electric_mute', 'Electric Guitar, short', 'Guitars', 'the same guitar with short notes, four takes of each: for riffs and funk', KARO + 'black-and-green-guitars', 'Samples/green/stac', r'staccato_NOTE_rr(?P<r>\d)\.wav', turns=4, step=3, seconds=0.8, mono=True, params=SHORT)
tuned('bass', 'Electric Bass', 'Basses', 'a bass guitar with round strings, played with the fingers', KARO + 'black-and-blue-basses', 'Samples/darkblack/reg', r'darkblack_NOTE_(?P<l>\w+)_rr(?P<r>\d)\.wav', layers=3, turns=2, step=3, seconds=4.0, mono=True, params='release=0.08')
tuned('upright_bass', 'Double Bass', 'Basses', 'a double bass plucked with the fingers, as in jazz', 'sfzinstruments/dsmolken.double-bass', 'pizz', r'pizz_NOTE_(?P<l>[fmp])(?P<r>[a-d])\.wav', layers=3, turns=2, step=3, seconds=3.2, mono=True, params='release=0.12')

# ---- drums
R = 'Samples/'
def rusty(where, name, mics=('cl', 'oh'), gains=(1.0, 0.6)):
    return [(f'{R}{where}/{m}', g) for m, g in zip(mics, gains)]
def rust(keys, where, code, mics=('cl', 'oh'), gains=(1.0, 0.6), **k):
    return piece(keys, RUSTY, rusty(where, code, mics, gains), code + r'_vl(?P<l>\d+)_rr(?P<r>\d)\.flac', **k)
SN, KK, TM = ('top', 'btm', 'oh'), ('kick', 'sn', 'oh'), ('cl', 'oh')
kit('rock', 'Rock Kit', 'a big old kit with a 24 inch kick, played with sticks: up to five layers and three takes of each piece, with its room', [
    rust([35, 36], 'kick_24/kick', 'k', KK, (1.0, 0.15, 0.5), layers=5, seconds=0.9, gain=2.0, soft=2),
    rust([38], 'snare_14/center', 'sn_center', SN, (1.0, 0.5, 0.7), layers=5, turns=3, seconds=1.0, gain=0.0),
    rust([40], 'snare_14/rimshot', 'sn_rims', SN, (1.0, 0.5, 0.7), layers=4, turns=2, seconds=1.0, gain=0.0),
    rust([37], 'snare_14/sidestick', 'sn_ss', SN, (1.0, 0.2, 0.6), layers=3, turns=2, seconds=0.5, gain=-5.0),
    rust([42, 44], 'hihat_14/cl', 'ht_cl', layers=4, seconds=0.5, gain=-9.0, pan=0.3, choke=1),
    rust([46], 'hihat_14/ho', 'ht_ho', layers=3, turns=2, seconds=2.5, gain=-9.0, pan=0.3, choke=1),
    rust([26], 'hihat_14/open', 'ht_open', layers=3, turns=2, seconds=3.5, gain=-8.0, pan=0.3, choke=1),
    rust([41, 43], 'tom_18/center', 't18', layers=4, turns=2, seconds=1.8, gain=-1.0, pan=-0.45),
    rust([45, 47], 'tom_15/center', 't15', layers=4, turns=2, seconds=1.6, gain=-1.5, pan=0.0),
    rust([48, 50], 'tom_14/center', 't14', layers=4, turns=2, seconds=1.4, gain=-1.5, pan=0.35),
    rust([49], 'crash_17/cr', 'cr', layers=3, turns=2, seconds=5.0, gain=-6.0, pan=0.45),
    rust([57], 'crash_sizzle_17/cr', 'crs', layers=3, turns=1, seconds=5.0, gain=-6.0, pan=-0.5),
    rust([52], 'china_18/cn', 'cn', layers=2, turns=1, seconds=4.0, gain=-6.0, pan=-0.6),
    rust([51, 59], 'ride_22/rd', 'rd', layers=4, turns=2, seconds=3.5, gain=-10.0, pan=-0.4),
    rust([53], 'ride_22/bl', 'rd_bl', layers=2, turns=2, seconds=3.5, gain=-10.0, pan=-0.4),
])
kit('brushes', 'Brush Kit', 'the same kit played with brushes, with a softer kick', [
    rust([35, 36], 'kick_24_nodamp/kick', 'k_nodamp', KK, (1.0, 0.2, 0.7), layers=3, turns=3, seconds=1.2, gain=-1.0),
    rust([38], 'snare_14/brush', 'sn_b', SN, (1.0, 0.4, 0.7), layers=4, turns=3, seconds=0.8),
    rust([40], 'snare_14/bdig', 'sn_bdig', SN, (1.0, 0.4, 0.7), layers=3, turns=2, seconds=0.8),
    rust([37], 'snare_14/sidestick', 'sn_ss', SN, (1.0, 0.2, 0.6), layers=2, turns=2, seconds=0.5, gain=-6.0),
    rust([42, 44], 'hihat_14/cl_brush', 'ht_cl_b', layers=3, seconds=0.5, gain=-9.0, pan=0.3, choke=1),
    rust([46], 'hihat_14/ho_brush', 'ht_ho_b', layers=3, turns=2, seconds=2.0, gain=-9.0, pan=0.3, choke=1),
    rust([41, 43], 'tom_18/brush', 't18_b', layers=3, turns=2, seconds=1.6, gain=-2.0, pan=-0.45),
    rust([45, 47], 'tom_15/brush', 't15_b', layers=3, turns=2, seconds=1.4, gain=-2.0),
    rust([48, 50], 'tom_14/brush', 't14_b', layers=3, turns=2, seconds=1.3, gain=-2.0, pan=0.35),
    rust([49, 57], 'crash_17/brush', 'cr_b', layers=2, turns=2, seconds=4.0, gain=-8.0, pan=0.45),
    rust([51, 53, 59], 'ride_22/brush', 'rd_b', layers=3, turns=2, seconds=3.0, gain=-9.0, pan=-0.4),
])
def metal(keys, what, close, wide=0.6, room=0.35, **k):
    # sixteen microphones heard every hit: the near ones with their place, those over the kit and those of the room
    mics = {**close, 'OHL': (wide, 0.0), 'OHR': (0.0, wide), 'AmbL': (room, 0.0), 'AmbR': (0.0, room)}
    where = f'DrumGizmo/MuldjordKit/Samples/{what}'
    return dict(piece(keys, METAL, [(where, g, rf'(?P<r>\d+)-{what}-{m}\.flac') for m, g in mics.items()], '', **k), sort=True)
kit('metal', 'Metal Kit', 'a large kit hit hard, with two kicks, in a room: up to six layers and five takes of each piece, by their near, high and far microphones', [
    metal([36], 'KdrumR', {'KdrumR': 1.0}, 0.35, 0.3, layers=4, turns=4, seconds=0.9, gain=2.0),
    metal([35], 'KdrumL', {'KdrumL': 1.0}, 0.35, 0.3, layers=4, turns=4, seconds=0.9, gain=2.0),
    metal([38], 'Snare', {'Snare_top': 1.0, 'Snare_bottom': 0.45}, layers=6, turns=5, seconds=1.1),
    metal([40], 'SnareRest', {'Snare_top': 1.0, 'Snare_bottom': 0.45}, layers=2, turns=3, seconds=0.8, gain=-3.0),
    metal([42, 44], 'HihatClosed', {'Hihat': (0.6, 1.0)}, layers=5, turns=4, seconds=0.6, gain=-9.0, choke=1),
    metal([46, 26], 'HihatOpen', {'Hihat': (0.6, 1.0)}, layers=5, turns=3, seconds=2.6, gain=-9.0, choke=1),
    metal([48, 50], 'Tom1', {'Tom1': (0.65, 1.0)}, layers=4, turns=2, seconds=1.6, gain=-1.0),
    metal([45, 47], 'Tom2', {'Tom2': (0.9, 0.9)}, layers=4, turns=2, seconds=1.8, gain=-1.0),
    metal([43], 'Tom3', {'Tom3': (1.0, 0.7)}, layers=4, turns=2, seconds=2.0, gain=-1.0),
    metal([41], 'Tom4', {'Tom4': (1.0, 0.45)}, layers=4, turns=2, seconds=2.2, gain=-1.0),
    metal([49], 'CrashL', {}, 1.0, 0.4, layers=3, turns=2, seconds=4.5, gain=-6.0),
    metal([57], 'CrashR', {}, 1.0, 0.4, layers=3, turns=2, seconds=4.5, gain=-6.0),
    metal([52], 'China', {}, 1.0, 0.4, layers=3, turns=2, seconds=4.0, gain=-6.0),
    metal([51], 'RideR', {'RideR': (0.4, 0.7)}, 0.5, 0.2, layers=4, turns=2, seconds=3.5, gain=-10.0),
    metal([59], 'RideL', {'RideL': (0.7, 0.4)}, 0.5, 0.2, layers=4, turns=2, seconds=3.5, gain=-10.0),
    metal([53], 'RideRBell', {'RideR': (0.4, 0.7)}, 0.5, 0.2, layers=4, turns=2, seconds=3.5, gain=-10.0),
])
def jazz(keys, what, code, mics=(('mid', 1.0), ('oh', 0.8)), rr=True, **k):
    name = r'(?:mid|oh|kickmic)_' + what + '_' + code + r'_vl(?P<l>\d+)' + (r'_rr(?P<r>\d)' if rr else '') + r'\.flac'
    return piece(keys, JAZZ, [(f'{R}{m}/{what}', g) for m, g in mics], name, **k)
kit('jazz', 'Jazz Kit', 'a small tuned kit in a good room, open and light', [
    jazz([35, 36], 'kick', 'snon', (('kickmic', 1.0), ('mid', 0.8), ('oh', 0.6)), layers=4, turns=3, seconds=1.0, gain=1.0),
    jazz([38], 'snare', 'center', rr=False, layers=9, turns=1, seconds=1.0),
    jazz([40], 'snare', 'rimshot', rr=False, layers=5, turns=1, seconds=1.0),
    jazz([37], 'snare', 'crossstick', rr=False, layers=5, turns=1, seconds=0.6, gain=-5.0),
    jazz([42], 'hh', 'closed', layers=4, turns=3, seconds=0.5, gain=-10.0, pan=0.25, choke=1),
    jazz([44], 'hh', 'pedal', layers=3, turns=3, seconds=0.5, gain=-10.0, pan=0.25, choke=1),
    jazz([46], 'hh', 'half', layers=3, turns=2, seconds=2.0, gain=-10.0, pan=0.25, choke=1),
    jazz([41, 43, 45], 'ltom', 'center', rr=False, layers=6, turns=1, seconds=1.8, gain=-1.5, pan=-0.35),
    jazz([47, 48, 50], 'htom', 'center', rr=False, layers=6, turns=1, seconds=1.5, gain=-1.5, pan=0.3),
    jazz([49, 57], 'crash', 'crash', layers=3, turns=2, seconds=5.0, gain=-7.0, pan=0.4),
    jazz([51, 59], 'ride', 'ride', layers=3, turns=3, seconds=4.0, gain=-9.0, pan=-0.35),
    jazz([53], 'ride', 'bell', layers=3, turns=2, seconds=4.0, gain=-9.0, pan=-0.35),
])
def hand(keys, what, name, **k):
    return piece(keys, JAZZ, [(f'{R}perc/mid/{what}', 1.0)], name, **k)
kit('hands', 'Hand Percussion', 'congas, bongos, shaker, tambourine and the rest of the table, with many takes of each', [
    hand([60], 'bongoh', r'BongoH_Hit1_v(?P<l>\d)_rr(?P<r>\d)_Mid\.wav', turns=4, seconds=0.6, pan=0.3),
    hand([61], 'bongol', r'BongoL_Hit1_v(?P<l>\d)_rr(?P<r>\d)_Mid\.wav', turns=4, seconds=0.7, pan=0.2),
    hand([62], 'conga', r'Conga_17_HitHM1_(?P<l>\d+)_\d+_rr(?P<r>\d)_Mid\.wav', turns=4, seconds=0.6, gain=-3.0, pan=-0.2),
    hand([63], 'conga', r'Conga_22_HitN_(?P<l>\d+)_\d+_rr(?P<r>\d)_Mid\.wav', turns=4, seconds=0.9, pan=-0.2),
    hand([64], 'tumba', r'Tumba_24_HitN_(?P<l>\d+)_\d+_rr(?P<r>\d)_Mid\.wav', turns=3, seconds=1.0, pan=-0.3),
    hand([56], 'cowbell', r'Cowbell1_Normal_v(?P<l>\d)_rr(?P<r>\d)_Mid\.wav', turns=3, seconds=0.6, gain=-6.0, pan=0.15),
    hand([54], 'tambourine', r'Tamb1_Shake_rr(?P<r>\d+)_Mid\.wav', turns=5, seconds=0.5, gain=-6.0, pan=-0.35),
    hand([67], 'agogo', r'Agogo_High_v(?P<l>\d)_rr(?P<r>\d)_Mid\.wav', turns=3, seconds=0.8, gain=-6.0, pan=0.4),
    hand([68], 'agogo', r'Agogo_Low_v(?P<l>\d)_rr(?P<r>\d)_Mid\.wav', turns=3, seconds=0.8, gain=-6.0, pan=0.4),
    hand([69], 'cabasa', r'Cabasa1_Rub_v(?P<l>\d)_rr(?P<r>\d)_Mid\.wav', turns=5, seconds=0.5, gain=-7.0, pan=0.35),
    hand([70], 'shaker', r'LShaker_Shake1D_rr(?P<r>\d)_Mid\.wav', turns=6, seconds=0.4, gain=-7.0, pan=0.45),
    hand([82], 'shaker', r'LShaker_Shake1U_rr(?P<r>\d)_Mid\.wav', turns=6, seconds=0.4, gain=-9.0, pan=0.45),
    hand([73], 'guiro', r'Guiro_Fast_rr(?P<r>\d)_Mid\.wav', turns=3, seconds=0.5, gain=-6.0, pan=-0.45),
    hand([74], 'guiro', r'Guiro_Med_rr(?P<r>\d)_Mid\.wav', turns=3, seconds=0.9, gain=-6.0, pan=-0.45),
    hand([75], 'claves', r'Claves1_Hit_v(?P<l>\d)_rr(?P<r>\d)_Mid\.wav', turns=3, seconds=0.4, gain=-6.0),
    hand([58], 'vibraslap', r'Vibraslap1_1_Hit_(?P<l>\d+)_\d+_rr(?P<r>\d)_Mid\.wav', turns=2, seconds=2.0, gain=-7.0),
    hand([80], 'triangle', r'Triangle1_HitM_v(?P<l>\d)_rr(?P<r>\d)_Mid\.wav', turns=3, seconds=0.5, gain=-9.0, choke=2, pan=0.5),
    hand([81], 'triangle', r'Triangle1_Hit_v(?P<l>\d)_rr(?P<r>\d)_Mid\.wav', turns=3, seconds=3.0, gain=-9.0, choke=2, pan=0.5),
    hand([83], 'sleighbells', r'Sleighbells_Hit_rr(?P<r>\d)_Mid\.wav', turns=4, seconds=0.8, gain=-9.0),
    piece([39], VCSL, [(STRUCK + 'Claps', 1.0)], r'Clap_rr(?P<r>\d)\.wav', turns=6, seconds=0.5, gain=-3.0),
    piece([36], VCSL, [(STRUCK + 'Cajon', 1.0)], r'Cajon_hit1_(?P<l>\w+)_rr(?P<r>\d)\.wav', turns=2, seconds=0.6, gain=0.0),
    piece([38], VCSL, [(STRUCK + 'Cajon', 1.0)], r'Cajon_hit3_(?P<l>\w+)_rr(?P<r>\d)\.wav', turns=2, seconds=0.5, gain=-2.0),
    piece([84], VCSL, [(STRUCK + 'Bell Tree/Stroke', 1.0)], r'BellTree_Stroke_(?P<r>\d+)_Mid\.wav', turns=2, seconds=4.0, gain=-9.0),
], group='Percussion', names={36: 'Cajon low', 38: 'Cajon high'})
kit('battery', 'Orchestral Percussion', 'the back of an orchestra: bass drum and gong low, snares, cymbals that clash or swell, triangle', [
    piece([35, 36], VSCO, [('Percussion', 1.0)], r'BDrumNewhit_v(?P<l>\d)_rr(?P<r>\d)_Sum\.wav', layers=4, turns=2, seconds=3.5, gain=3.0),
    piece([38], VSCO, [('Percussion', 1.0)], r'Snare2-HitSN_v(?P<l>\d)_rr(?P<r>\d)_Sum\.wav', layers=4, turns=2, seconds=0.9),
    piece([40], VSCO, [('Percussion', 1.0)], r'Snare2-HitNS_v(?P<l>\d)_rr(?P<r>\d)_Sum\.wav', layers=4, turns=2, seconds=0.9, gain=-1.0),
    piece([39], VSCO, [('Percussion', 1.0)], r'Snare2-rollSN_v(?P<l>\d)_rr1_Sum\.wav', layers=2, turns=1, seconds=4.0, gain=-3.0),
    piece([49, 57], VSCO, [('Percussion', 1.0)], r'cymbal-crash1_(?P<l>\w+)_rr(?P<r>\d)\.wav', layers=3, turns=2, seconds=5.0, gain=-2.0),
    piece([51], VSCO, [('Percussion', 1.0)], r'susCymb1-hitstick_(?P<l>\w+)_rr(?P<r>\d)\.wav', layers=3, turns=1, seconds=4.0, gain=-5.0),
    piece([53], VSCO, [('Percussion', 1.0)], r'susCymb1-hit_(?P<l>\w+)_rr(?P<r>\d)\.wav', layers=3, turns=1, seconds=5.0, gain=-3.0),
    piece([55], VSCO, [('Percussion', 1.0)], r'susCymb1-cresc-Short_v1\.wav', layers=1, turns=1, seconds=6.0, gain=-3.0),
    piece([56], VSCO, [('Percussion', 1.0)], r'susCymb1-cresc-Median_v1\.wav', layers=1, turns=1, seconds=8.0, gain=-3.0),
    piece([52], VCSL, [(STRUCK + 'Gong 1', 1.0)], r'gong_(?P<l>p|mf|f|fff)\.wav', layers=3, turns=1, seconds=9.0, gain=0.0),
    piece([54], VSCO, [('Percussion', 1.0)], r'Tamb1-Hit_v(?P<l>\d)_rr(?P<r>\d)_Sum\.wav', layers=2, turns=2, seconds=0.6, gain=-6.0),
    piece([81], VSCO, [('Percussion', 1.0)], r'Triangle6-Hit_v(?P<l>\d)_rr(?P<r>\d)_Sum\.wav', layers=2, turns=2, seconds=3.5, gain=-9.0, choke=2),
    piece([80], VSCO, [('Percussion', 1.0)], r'Triangle6-HitM_v(?P<l>\d)_rr(?P<r>\d)_Sum\.wav', layers=2, turns=2, seconds=0.5, gain=-9.0, choke=2),
    piece([83], VSCO, [('Percussion', 1.0)], r'Sleighbells_Hit_v1_rr(?P<r>\d)_Mid\.wav', layers=1, turns=2, seconds=0.8, gain=-9.0),
    piece([34], VSCO, [('Percussion', 1.0)], r'Anvil_Hit1_v(?P<l>\d)_Sum\.wav', layers=2, turns=1, seconds=2.0, gain=-5.0),
], group='Percussion', names={35: 'Bass drum 2', 36: 'Bass drum', 39: 'Snare roll', 40: 'Snare, no wires', 49: 'Clash cymbals', 57: 'Clash cymbals 2', 51: 'Cymbal, stick', 53: 'Cymbal, mallet', 55: 'Swell short', 56: 'Swell long', 52: 'Gong'})

# ---- strings
S = 'Strings/'
BOW, SPIC, PIZZ, TREM = 'attack=0.03 release=0.3', 'release=0.5', 'release=0.6', 'attack=0.02 release=0.3'
RR = r'_v(?P<l>\d)_(?:rr|RR)(?P<r>\d)\.wav'
for key, title, folder, bow, spic, pizz, trem in [
    ('violins', 'Violins', 'Violin Section', ('susVib', r'VlnEns_susVib_NOTE_v(?P<l>\d)\.wav'), ('Spic', 'VlnEns_Spic_NOTE' + RR), ('Pizz', 'VlnEns_Pizz_NOTE' + RR), ('Trem', r'VlnEns_Trem_NOTE_v(?P<l>\d)\.wav')),
    ('violas', 'Violas', 'Viola Section', ('susvib', r'ViolaEns_susvib_NOTE_v(?P<l>\d)_1\.wav'), ('spic', 'Violas_spic_NOTE' + RR), ('pizz', 'ViolaEns_pizz_NOTE' + RR), ('trem', r'Violas_trem_NOTE_v(?P<l>\d)_rr1\.wav')),
    ('cellos', 'Cellos', 'Cello Section', ('susvib', r'susvib_NOTE_v(?P<l>\d)_1\.wav'), ('spic', 'spic_NOTE' + RR), ('pizzT', 'pizzT_NOTE' + RR), ('trem', r'trem_NOTE_v(?P<l>\d)_1\.wav')),
    ('basses', 'Contrabass', 'Solo Contrabass', ('SusVib', r'BKCtbss_SusVib_NOTE_v(?P<l>\d)_rr1\.wav'), ('Spic', 'BKCtbss_Spic_NOTE' + RR), ('Pizz', 'BKCtbss_Pizz_NOTE' + RR), ('Trem', r'BKCtbss_Trem_NOTE_v(?P<l>\d)_rr1\.wav')),
]:
    who = 'a section of ' + title.lower() if key != 'basses' else 'an orchestral contrabass'
    tuned(key, title, 'Strings', f'{who}, held notes with vibrato', VSCO, S + f'{folder}/{bow[0]}', bow[1], loop=True, seconds=4.2, params=BOW)
    tuned(key + '_spic', title + ', spiccato', 'Strings', f'{who}, short notes that bounce, with two takes', VSCO, S + f'{folder}/{spic[0]}', spic[1], turns=2, layers=2, seconds=0.9, params=SPIC)
    tuned(key + '_pizz', title + ', pizzicato', 'Strings', f'{who}, plucked, with two takes', VSCO, S + f'{folder}/{pizz[0]}', pizz[1], turns=2, layers=2, seconds=1.3, params=PIZZ)
    tuned(key + '_trem', title + ', tremolo', 'Strings', f'{who}, tremolo', VSCO, S + f'{folder}/{trem[0]}', trem[1], loop=True, seconds=3.4, params=TREM)
tuned('violin', 'Solo Violin', 'Strings', 'one violin with vibrato', VSCO, S + 'Solo Violin/Arco Vib', r'LLVln_ArcoVib_NOTE_(?P<l>[pf])\.wav', loop=True, seconds=4.5, params='attack=0.02 release=0.2')
tuned('cello', 'Solo Cello', 'Strings', 'one cello, near', 'sfzinstruments/karoryfer-bigcat.cello', 'Samples/sus', r'NOTE_(?P<l>\w+)_d\.wav', layers=3, soft=1, loop=True, seconds=4.5, params='attack=0.02 release=0.2')
tuned('harp', 'Concert Harp', 'Strings', 'a pedal harp', VCSL, 'Chordophones/Composite Chordophones/Concert Harp', r'KSHarp_NOTE_(?P<l>mf|f)\d\.wav', seconds=5.0, params='release=1.6')
for art, title, about, params in [('', 'Orchestral Strings', 'the whole string section, held: contrabass, cellos, violas and violins, each in its part of the keyboard', BOW), ('_spic', 'Orchestral Strings, spiccato', 'the whole string section with short notes that bounce', SPIC), ('_pizz', 'Orchestral Strings, pizzicato', 'the whole string section, plucked', PIZZ), ('_trem', 'Orchestral Strings, tremolo', 'the whole string section, tremolo', TREM)]:
    mix('strings' + art, title, 'Strings', about, [('basses' + art, 0, 38), ('cellos' + art, 39, 54), ('violas' + art, 55, 64), ('violins' + art, 65, 127)], params)

# ---- brass and winds
for key, title, group, about, sus, stac in [
    ('trumpet', 'Trumpet', 'Brass', 'a trumpet', ('Brass/Trumpet/susvib', r'Sum_SHTrumpet_susvib_NOTE_v(?P<l>\d)_rr1\.wav'), ('Brass/Trumpet/stac', r'Sum_SHTrumpet_stac_NOTE' + RR)),
    ('horn', 'French Horn', 'Brass', 'a French horn', ('Brass/F Horn/sus', r'MOHorn_sus_NOTE_v(?P<l>\d)_1\.wav'), ('Brass/F Horn/stac', r'MOHorn_stac_NOTE' + RR)),
    ('trombone', 'Trombone', 'Brass', 'a tenor trombone', ('Brass/Tenor Trombone/sus', r'tenortbn_sus_NOTE_v(?P<l>\d)_1\.wav'), ('Brass/Tenor Trombone/stac', r'tenortbn_stac_NOTE' + RR)),
    ('tuba', 'Tuba', 'Brass', 'a tuba', ('Brass/Tuba/sus', r'Tuba3_sus_NOTE_v(?P<l>\d)_rr1_Mid\.wav'), ('Brass/Tuba/stac', r'Tuba3_stac_NOTE_v(?P<l>\d)_rr(?P<r>\d)_Sum\.wav')),
    ('flute', 'Flute', 'Woodwinds', 'a flute', ('Woodwinds/Flute/susvib', r'LDFlute_susvib_NOTE_v(?P<l>\d)_1\.wav'), ('Woodwinds/Flute/stac', r'LDFlute_stac_NOTE' + RR)),
    ('oboe', 'Oboe', 'Woodwinds', 'an oboe', ('Woodwinds/Oboe/Vib', r'Oboe_Vib_NOTE_v(?P<l>\d)_Main\.wav'), ('Woodwinds/Oboe/Stacc', r'Oboe_Stacc_NOTE_v(?P<l>\d)_rr(?P<r>\d)_Main\.wav')),
    ('clarinet', 'Clarinet', 'Woodwinds', 'a clarinet', ('Woodwinds/Clarinet/susLong', r'DCClar_susLong_NOTE_v(?P<l>\d)_rr1_sum\.wav'), ('Woodwinds/Clarinet/stac', r'DCClar_stac_NOTE_v(?P<l>\d)_rr(?P<r>\d)_sum\.wav')),
    ('bassoon', 'Bassoon', 'Woodwinds', 'a bassoon', ('Woodwinds/Bassoon/sus', r'PSBassoon_NOTE_v(?P<l>\d)_1\.wav'), ('Woodwinds/Bassoon/stac', r'PSBassoon_NOTE' + RR)),
]:
    tuned(key, title, group, f'{about}, held notes', VSCO, *sus, layers=3, loop=True, seconds=4.0, params='attack=0.012 release=0.15')
    tuned(key + '_stac', title + ', short', group, f'{about}, short notes with two takes', VSCO, *stac, layers=2, turns=2, seconds=0.8, params='release=0.4')
tuned('piccolo', 'Piccolo', 'Woodwinds', 'a piccolo, over all the orchestra', VSCO, 'Woodwinds/Piccolo/Sus', r'piccolo_NOTE_sustain1\.wav', loop=True, seconds=4.0, params='attack=0.012 release=0.15')
tuned('sax', 'Tenor Sax', 'Woodwinds', 'a tenor saxophone with vibrato, near', VCSL, 'Aerophones/Reed Aerophones/Tenor Saxophone/Vibrato', r'BrettTenor_Vib_Main_NOTE_var\d\.wav', loop=True, seconds=4.5, params='attack=0.008 release=0.12')
tuned('recorder', 'Alto Recorder', 'Woodwinds', 'a baroque recorder', VCSL, 'Aerophones/Edge-blown Aerophones/Baroque Alto Recorder/SusVib', r'AltRecorder_SusVib_NOTE_rr1_Main\.wav', loop=True, seconds=4.0, params='attack=0.008 release=0.12 vel=0.4')
mix('brass', 'Orchestral Brass', 'Brass', 'tuba, trombone, horn and trumpet, each in its part of the keyboard, held', [('tuba', 0, 40), ('trombone', 41, 52), ('horn', 53, 64), ('trumpet', 65, 127)], 'attack=0.012 release=0.2')
mix('brass_stac', 'Orchestral Brass, short', 'Brass', 'the whole brass with short notes', [('tuba_stac', 0, 40), ('trombone_stac', 41, 52), ('horn_stac', 53, 64), ('trumpet_stac', 65, 127)], 'release=0.4')
mix('winds', 'Orchestral Woodwinds', 'Woodwinds', 'bassoon, clarinet, oboe and flute, each in its part of the keyboard, held', [('bassoon', 0, 54), ('clarinet', 55, 66), ('oboe', 67, 76), ('flute', 77, 127)], 'attack=0.012 release=0.15')

# ---- tuned percussion
# the note of each kettledrum, measured by hand: other modes sound louder than it
DRUMS = {1: 41.45, 2: 46.8, 3: 49.48, 4: 52.45, 5: 54.55}
tuned('timpani', 'Timpani', 'Percussion', 'five kettledrums with two takes', VCSL, SKINS + 'Timpani 1/Hit', r'Timpani(?P<drum>\d)_Hit_v(?P<l>\d)_rr(?P<r>\d)_Sum\.wav', turns=2, seconds=3.5, params='release=2.5')
tuned('marimba', 'Marimba', 'Percussion', 'a marimba with medium mallets', VCSL, STRUCK + 'Marimba', r'Marimba_hit_Outrigger_NOTE_(?P<l>\w+)_01\.wav', seconds=2.2, tune=False, params='release=1.5')
tuned('vibes', 'Vibraphone', 'Percussion', 'a vibraphone with soft mallets', VCSL, STRUCK + 'Vibraphone/Soft Mallets', r'Vibes_soft_NOTE_v(?P<l>\d)_rr\d_Main\.wav', seconds=6.0, tune=False, params='release=1.2')
tuned('xylophone', 'Xylophone', 'Percussion', 'a xylophone', VCSL, STRUCK + 'Xylophone/Medium Mallets', r'Xylo_Medium_NOTE_(?P<l>\w+)_01_far\.wav', seconds=1.0, tune=False, params='release=0.8')
tuned('glockenspiel', 'Glockenspiel', 'Percussion', 'a glockenspiel', VCSL, STRUCK + 'Glockenspiel', r'glock_(?P<l>\w+)_NOTE_\d+\.wav', layers=2, seconds=4.0, tune=False, params='release=2.5')
tuned('bells', 'Tubular Bells', 'Percussion', 'orchestral chimes', VCSL, STRUCK + 'Tubular Bells 1', r'chimes_NOTE_(?P<l>\w+)_rr\d\.wav', layers=2, seconds=7.0, tune=False, params='release=4')
tuned('handbells', 'Hand Chimes', 'Percussion', 'chimes held in the hand, round and soft', VCSL, STRUCK + 'Hand Chimes', r'sus_NOTE_r01_main\.wav', seconds=5.0, tune=False, params='release=1.5')
tuned('kalimba', 'Kalimba', 'World', 'a thumb piano of Tanzania', VCSL, 'Idiophones/Plucked Idiophones/Kalimba, Tanzania', r'MBira3_pluck_Main_NOTE_k\d+_50_100_rr2\.wav', seconds=2.5, params='release=1.5')
tuned('steelpan', 'Steel Drum', 'World', 'a chromatic tenor steel drum', 'sfzinstruments/jlearman.SteelDrum', 'flac', r'SteelDrum_\d+_+NOTE_(?P<l>\d)\.flac', layers=3, step=2, seconds=2.2, tune=False, params='release=0.8')
tuned('dantranh', 'Dan Tranh', 'World', 'a zither of Vietnam, plucked', VCSL, ZITHERS + 'Dan Tranh/Normal', r'NOTE_(?P<l>mf|f|ff)_1\.wav', layers=2, seconds=3.5, params='release=0.8')
tuned('zither', 'Hungarian Zither', 'World', 'a zither played with a pick, two takes', 'sfzinstruments/hungarian_zither', 'Samples/mel', r'prime_zither_NOTE_mel_rr(?P<r>\d)\.flac', turns=2, step=2, seconds=3.5, params='release=0.8')
tuned('erhu', 'Erhu', 'World', 'a Chinese fiddle of two strings', 'sfzinstruments/aliexpress-erhu', 'Samples/sus', r'erhu_NOTE_sus_rr1\.wav', step=2, loop=True, seconds=4.0, params='attack=0.02 release=0.2')
tuned('harmonica', 'Harmonica', 'World', 'a chromatic harmonica with vibrato', VCSL, 'Aerophones/Free Aerophones/Harmonica-Hohner-Super64/Sustains/Vib', r'Hohner-Super64_Vib_NOTE\.wav', loop=True, seconds=4.0, params='attack=0.01 release=0.1')
