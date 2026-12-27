"""For the Sorcerer only, so far. Needs Python 3.11 or newer and the program built with `cargo build --release`.

Look for a better rotation by changing one a little, again and again, and keeping what does more damage.

  rules   improve a rule list (an APL), so it still works at any fight length
  prune   drop every rule and condition that is not worth its place, to make it playable
  script  improve a fixed list of casts for one exact fight length
  write   turn a rule list into such a fixed list, as a start for 'script'

  python tools/search.py rules rotations/sorcerer/double_hellfire_guide.txt -c characters/example_sorcerer.toml -t 200 --vary 70 --speeds 5 --secs 120 -o new.txt
  python tools/search.py write rotations/sorcerer/main.txt -t 60 -o list.txt

Lessons: start from several different rotations; average over a few combat speeds (--speeds 5) and
fight lengths for rules, or lucky timing wins; scripts beat rules by 3 to 6% at one exact length. It uses every core.
"""
import argparse, itertools, json, os, pathlib, random, re, shutil, statistics as st, subprocess, sys, tempfile, time, tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
EXE = ROOT / ('target/release/aion2-sim' + ('.exe' if os.name == 'nt' else ''))
TMP = pathlib.Path(tempfile.mkdtemp(prefix='aion2_search_'))
CLASS = 'sorcerer'  # the rules below that start a search are for this one only
STIGMAS = []  # filled in by main
CHAIN = 'flame_arrow_chain'
STEP = '(flame_arrow.last or burst.last or pyroclasm.last)'
ICE = 'not (ice_chain.last or cold_wave.last)'

# ---------------------------------------------------------------- running the simulator


class Bench:
    """One character, fight length and data folder; scores many rotations at once in the same fights."""

    def __init__(self, a):
        self.a, self.text = a, open(a.character, encoding='utf-8').read()
        build = tomllib.loads(self.text)
        if build.get('class', CLASS) != CLASS:
            sys.exit(f"{a.character} is a {build['class']}; this tool only knows how to change rotations of the {CLASS}")
        self.speed = float(build['stats']['combat_speed'])
        n = a.speeds
        self.speeds = [self.speed + (i - (n - 1) / 2) * 0.9 for i in range(n)]
        self.data = ROOT / 'data'
        if a.timing:
            self.data = TMP / 'data'
            shutil.copytree(ROOT / 'data', self.data)
            shutil.copyfile(a.timing, self.data / 'sorcerer/timing.toml')
            if a.overheated_margin:
                f = self.data / 'sorcerer/skills.toml'
                t, n = re.subn(r'(?m)^overheated_margin = \S+', f'overheated_margin = {a.overheated_margin}', f.read_text(encoding='utf-8'))
                assert n == 1
                f.write_text(t, encoding='utf-8')
        self.stigmas = [s for s in tomllib.loads(self.text)['stigmas'] if s not in ('other', 'arctic_armor')]
        self.illusion = 4 in build.get('specs', {}).get('winters_shackles', [])

    def score(self, rotations, fights, seed):
        """Mean damage in millions of each rotation text."""
        total = [0.0] * len(rotations)
        for k in range(0, len(rotations), 60):  # Windows limits the length of a command
            part = rotations[k:k + 60]
            for i, r in enumerate(part):
                (TMP / f'{i}.txt').write_text(f'name: q{i}q\n' + re.sub(r'(?m)^name:.*\n', '', r), encoding='utf-8')
            for sp in self.speeds:
                (TMP / 'c.toml').write_text(re.sub(r'(?m)^combat_speed\s*=\s*[\d.]+', f'combat_speed = {sp:.2f}', self.text, count=1), encoding='utf-8')
                cmd = [EXE, 'run', '-c', TMP / 'c.toml', '--data', self.data, '-t', str(self.a.time), '--vary', str(self.a.vary), '-n', str(fights), '--seed', str(seed)]
                cmd += (['--from-hit'] if self.a.from_hit else []) + [x for i in range(len(part)) for x in ('-r', TMP / f'{i}.txt')]
                p = subprocess.run(cmd, capture_output=True, text=True, encoding='utf-8')
                if p.returncode:
                    raise RuntimeError(p.stderr[:400])
                for i, x in re.findall(r'(?m)^q(\d+)q\s+([\d.]+)M', p.stdout)[:len(part)]:
                    total[k + int(i)] += float(x) / len(self.speeds)
        return total

    def timeline(self, rotation, exact=True):
        d = self.data
        if exact:
            d = TMP / 'exact'
            if not d.exists():
                shutil.copytree(self.data, d)
                t = (d / 'sorcerer/timing.toml').read_text(encoding='utf-8')
                (d / 'sorcerer/timing.toml').write_text(re.sub(r'(?m)^jitter = \S+', 'jitter = 0.0', t), encoding='utf-8')
        (TMP / 't.txt').write_text(rotation, encoding='utf-8')
        o = subprocess.run([EXE, 'timeline', '-c', self.a.character, '-r', TMP / 't.txt', '--data', d, '-t', str(self.a.time + 3)], capture_output=True, text=True, encoding='utf-8').stdout
        return [(float(t), n.strip()) for t, n in re.findall(r'(?m)^\s+([\d.]+)\s{2}(.+)$', o)]


def climb(bench, pop, change, to_text, secs, seed, fights=60, keep=12, kids=60, price=lambda g: 0.0):
    """Keep the best of many small changes. Survivors are scored again in new fights every round and averaged."""
    R, seen, t0, rounds = random.Random(seed), {}, time.time(), 0
    while time.time() - t0 < secs:
        rounds += 1
        every, texts = [], []
        for g in pop + [change(R.choice(pop[:4] if R.random() < 0.6 else pop), R) for _ in range(kids)]:
            t = to_text(g)
            if t not in texts:
                every.append(g)
                texts.append(t)
        try:
            f = bench.score(texts, fights, rounds * 7919 + seed)
        except RuntimeError:
            continue  # a change made a rule that cannot be read
        old = [i for i, t in enumerate(texts) if t in seen]
        now = st.mean(f[i] for i in old) if old else f[0]
        before = st.mean(seen[texts[i]][0] for i in old) if old else f[0]
        new = {}
        for t, x in zip(texts, f):
            m, k = seen.get(t, (0.0, 0))
            w = min(k, 15)
            new[t] = ((m * w + x - now + before) / (w + 1), k + 1)
        rank = sorted(range(len(every)), key=lambda i: -(new[texts[i]][0] * (1 - price(every[i])) - (0.02 if new[texts[i]][1] < 2 else 0)))[:keep]
        pop, seen = [every[i] for i in rank], {texts[i]: new[texts[i]] for i in rank}
    return pop, rounds


# ---------------------------------------------------------------- rule lists: (opener, [(skill, condition)])


HEAD = {'requires:': [], 'optional:': []}  # what the starting rotations declare; every candidate and the result keep it


def parse(text):
    opener, rules, at = [], [], None
    for l in text.split('\n'):
        l = l.split('#')[0].strip()
        if not l or l.startswith(('name:', 'class:')):
            continue
        if l in ('requires:', 'optional:', 'opener:', 'priority:'):
            at = l
        elif at in HEAD:
            if l not in HEAD[at]:
                HEAD[at].append(l)
        elif at == 'opener:':
            opener.append(l)
        else:
            a, _, c = l.partition(' if ')
            rules.append((a.strip(), c.strip()))
    return opener, rules


def head():
    return f'class: {CLASS}\n' + ''.join(k + '\n' + '\n'.join(v) + '\n\n' for k, v in HEAD.items() if v)


def rule_text(g):
    return head() + 'opener:\n' + '\n'.join(g[0]) + '\n\npriority:\n' + '\n'.join(a + (f' if {c}' if c else '') for a, c in g[1]) + '\n'


VARS = [f'{s}.cooldown' for s in ('hellfire', 'firestorm', 'wish', 'blaze', 'delayed_explosion', 'winters_shackles', 'bittercold_wind', 'fire_wall', 'cold_storm', 'element_enhancement')] + \
       [f'{b}.remains' for b in ('overheated', 'element_enhancement', 'wish', 'fragments', 'fire_wall', 'cold_storm', 'delayed_explosion')]
STATES = [f'{b}.up' for b in ('overheated', 'wish', 'element_enhancement', 'fragments', 'fire_wall', 'cold_storm', 'delayed_explosion')] + ['not overheated.up'] + ['remaining > 5', 'remaining < 10', 'time > 10', 'time < 15']


def rule_changer(bench, a):
    s5 = bench.stigmas
    lib = [('hellfire', 'overheated.remains > 0.8'), ('hellfire', 'not overheated.up and wish.cooldown < 5'), ('wish', ''), ('wish', 'hellfire.cooldown > 3'), ('blaze', ''), ('blaze', 'wish.cooldown < 3'),
           ('firestorm', 'overheated.up'), ('bittercold_wind', 'overheated.up'), ('bittercold_wind', 'wish.cooldown < 1'), ('winters_shackles', 'wish.cooldown < 1'), ('delayed_explosion', 'overheated.up'),
           ('delayed_explosion', 'remaining < 5'), ('fire_wall', ''), ('fire_wall', 'firestorm.cooldown > 0.4'), ('cold_storm', ''), ('cold_storm', 'not overheated.up'), ('element_enhancement', ''),
           ('assault_bombardment', 'overheated.up and firestorm.cooldown > 1'), ('glacial_smite', 'not overheated.up')]
    if bench.illusion:
        lib += [('winters_illusion', STEP), ('winters_illusion', 'pyroclasm.last')]
    if a.ice:
        lib += [('ice_chain', 'pyroclasm.last'), ('ice_chain', ICE)]
    if a.frost:
        lib += [('frost', 'pyroclasm.last'), ('frost', 'not overheated.up'), ('frost_burst', 'pyroclasm.last'), ('frost_burst', STEP)]
    lib = [x for x in lib if x[0] not in STIGMAS or x[0] in s5]
    start = ['hellfire', 'winters_shackles', 'bittercold_wind', 'blaze', 'firestorm', 'wish', 'flame_arrow'] + [s for s in s5 if s != 'steel_barrier']

    def atom(R):
        return R.choice(STATES) if R.random() < 0.5 else f"{R.choice(VARS)} {R.choice('<>')} {R.choice((0.3, 0.6, 1, 1.5, 2, 3, 4, 6, 8, 10, 14))}"

    def one(g, R):
        o, p = list(g[0]), list(g[1])
        for _ in range(R.choice((1, 1, 1, 2, 2, 3))):
            z, i = R.random(), R.randrange(len(p))
            if z < 0.30:  # a number
                c = [(j, m) for j, (_, x) in enumerate(p) for m in re.finditer(r'(?<![\w.])\d+(?:\.\d+)?', x)]
                if c:
                    j, m = R.choice(c)
                    v = max(0, round(float(m[0]) + R.choice((-1, 1)) * R.choice((0.1, 0.2, 0.3, 0.5, 1, 2, 4)), 1))
                    s, x = p[j]
                    p[j] = (s, x[:m.start()] + f'{v:g}' + x[m.end():])
            elif z < 0.50:  # the order
                x = p.pop(i)
                p.insert(R.randrange(len(p) + 1) if R.random() < 0.5 else max(0, min(len(p), i + R.choice((-2, -1, 1, 2)))), x)
            elif z < 0.58 and len(p) > 9:
                p.pop(i)
            elif z < 0.70:
                p.insert(R.randrange(len(p)), R.choice(lib))
            elif z < 0.80:
                s, c = p[i]
                p[i] = (s, f'({c}) and {atom(R)}' if c else atom(R))
            elif z < 0.86:
                s, c = p[i]
                q = parts(c)
                if len(q) > 1:
                    q.pop(R.randrange(len(q)))
                    p[i] = (s, ' and '.join(q))
            elif o:
                y = R.random()
                if y < 0.4 and len(o) > 1:
                    b, c = R.sample(range(len(o)), 2)
                    o[b], o[c] = o[c], o[b]
                elif y < 0.75 and len(o) < 14:
                    o.insert(R.randrange(len(o) + 1), R.choice(start))
                elif len(o) > 1:
                    o.pop(R.randrange(len(o)))
        return o, [x for x in p if x[0] != CHAIN][:44] + [(CHAIN, '')]
    return one


def parts(c):
    """The pieces of a condition joined by 'and', outside brackets."""
    out, depth, cur = [], 0, ''
    for t in re.split(r'( and |\(|\))', c):
        depth += (t == '(') - (t == ')')
        if t == ' and ' and depth == 0:
            out.append(cur)
            cur = ''
        else:
            cur += t
    out = [x.strip() for x in out + [cur] if x.strip()]
    if len(out) == 1 and out[0].startswith('(') and out[0].endswith(')') and ' or ' not in out[0]:
        return parts(out[0][1:-1])
    return out


def prune(bench, g, worth):
    """Drop whatever gains less than `worth` percent, the least useful first."""
    seed = 50
    while True:
        seed += 1
        v = [(3, (g[0], g[1][:i] + g[1][i + 1:])) for i, x in enumerate(g[1]) if x[0] != CHAIN]
        for i, (s, c) in enumerate(g[1]):
            q = parts(c)
            v += [(1, (g[0], g[1][:i] + [(s, ' and '.join(q[:z] + q[z + 1:]))] + g[1][i + 1:])) for z in range(len(q))]
        f = bench.score([rule_text(g)] + [rule_text(x) for _, x in v], 150, seed)
        k = max(range(len(v)), key=lambda i: f[i + 1] / f[0] + worth / 100 * v[i][0])
        if f[k + 1] / f[0] - 1 + worth / 100 * v[k][0] < 0:
            return g
        g = v[k][1]


# ---------------------------------------------------------------- scripts: a list of casts

NAMES = {'Flame Arrow': 'flame_arrow', 'Burst': 'flame_arrow', 'Pyroclasm': 'flame_arrow', 'Cold Wave': 'ice_chain', 'Wish of Concentration': 'wish'}
cast = lambda n: NAMES.get(n, n.replace(' (Overheated)', '').lower().replace("'", '').replace(' ', '_'))


def script_text(s):
    return head() + 'opener:\n' + '\n'.join(s) + f'\n\npriority:\n{CHAIN}\n'


def script_changer(bench, a):
    big = ['hellfire', 'wish', 'winters_shackles', 'bittercold_wind', 'firestorm'] + [s for s in bench.stigmas if s != 'steel_barrier']
    acts = ['flame_arrow'] * 2 + ['blaze'] + big + (['ice_chain'] * 2 if a.ice else []) + (['winters_illusion'] if bench.illusion else []) + (['frost'] if a.frost else [])

    def one(s, R):
        s = list(s)
        put = lambda i, x: s.insert(max(0, min(len(s), i)), x)
        for _ in range(R.choice((1, 1, 1, 2, 2, 3))):
            z, i = R.random(), R.randrange(len(s))
            if z < 0.25:
                if i + 1 < len(s):
                    s[i], s[i + 1] = s[i + 1], s[i]
            elif z < 0.50:
                put(i + R.choice((-6, -4, -3, -2, 2, 3, 4, 6)), s.pop(i))
            elif z < 0.62:
                s.pop(i)
            elif z < 0.76:
                put(i, R.choice(acts))
            elif z < 0.84:
                s[i] = R.choice(acts)
            elif z < 0.92:
                j = R.choice([j for j, x in enumerate(s) if x in big])
                put(j + R.randint(-12, 12), s.pop(j))
            else:
                b = min(len(s), i + R.randint(2, 5))
                c, k = s[i:b], i + R.randint(-6, 6)
                del s[i:b]
                k = max(0, min(len(s), k))
                s[k:k] = c
        return s
    return one


def as_file(name, note, timeline):
    return f'name: {name}\nclass: {CLASS}\n# {note}\n\nopener:\n' + ''.join(f'{cast(n):<24}# {t:5.2f}  {n}\n' for t, n in timeline) + f'\npriority:\n{CHAIN}\n'


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('what', choices=['rules', 'prune', 'script', 'write'])
    p.add_argument('start', nargs='+', help='rotation files to start from; the first is the one to beat')
    p.add_argument('-c', '--character', default=str(ROOT / 'characters/example_sorcerer.toml'))
    p.add_argument('-o', '--out', required=True)
    p.add_argument('-t', '--time', type=float, default=60)
    p.add_argument('--vary', type=float, default=0)
    p.add_argument('--speeds', type=int, default=1, help='average over this many combat speeds, 0.9 points apart')
    p.add_argument('--secs', type=float, default=100)
    p.add_argument('--fights', type=int, default=60, help='per speed and round')
    p.add_argument('--seed', type=int, default=1)
    p.add_argument('--worth', type=float, default=0.04, help='prune: percent a condition must gain to stay; a whole rule 3 times that')
    p.add_argument('--from-hit', action='store_true')
    p.add_argument('--timing', help='another timing file')
    p.add_argument('--overheated-margin', type=float, default=0, help='seconds of Overheated that must be left at the big Hellfire (normally 0.1)')
    p.add_argument('--no-ice', dest='ice', action='store_false', help='never add Ice Chain')
    p.add_argument('--frost', action='store_true', help='also try Frost, and Frost Burst in rule lists')
    a = p.parse_args()
    if not EXE.exists():
        sys.exit(f'{EXE} is not there; run `cargo build --release` first')
    if not pathlib.Path(a.out).resolve().parent.is_dir():
        sys.exit(f'{a.out}: there is no such folder to write to')
    known = json.loads(subprocess.run([EXE, 'list', '--class', CLASS], capture_output=True, text=True, encoding='utf-8', check=True).stdout)
    STIGMAS.extend(s['name'] for s in known['skills'] if s['stigma'])
    b, texts = Bench(a), [open(f, encoding='utf-8').read() for f in a.start]
    b.score(texts, 1, 1)  # says at once if the character cannot use one of them
    if a.what == 'write':
        out = as_file(pathlib.Path(a.out).stem, f'From {pathlib.Path(a.start[0]).name}, {a.time:g} s.', [x for x in b.timeline(texts[0]) if x[0] < a.time])
    elif a.what == 'script':
        pop, n = climb(b, [parse(t)[0] for t in texts], script_changer(b, a), script_text, a.secs, a.seed, a.fights)
        f = b.score([script_text(s) for s in pop[:6]], 1500, 990001)
        s = pop[f.index(max(f))]
        out = as_file(pathlib.Path(a.out).stem, f'Found by tools/search.py in {n} rounds, {a.time:g} s.', b.timeline(script_text(s))[:len(s)])
    else:
        g = [parse(t) for t in texts]
        if a.what == 'rules':
            pop, n = climb(b, g, rule_changer(b, a), rule_text, a.secs, a.seed, a.fights, price=lambda g: 0.0002 * len(g[1]))
            f = b.score([rule_text(x) for x in pop[:6]], 600, 990001)
            best = pop[f.index(max(f))]
        else:
            best = prune(b, g[0], a.worth)
        out = f'name: {pathlib.Path(a.out).stem}\n' + rule_text(best)
    pathlib.Path(a.out).write_text(out, encoding='utf-8', newline='\n')
    old, new = b.score([texts[0], out], 2000, 424242)
    print(f'{a.out}: {new:.2f}M against {old:.2f}M, {100 * (new / old - 1):+.2f}% on fresh fights')


if __name__ == '__main__':
    try:
        main()
    finally:
        shutil.rmtree(TMP, ignore_errors=True)
