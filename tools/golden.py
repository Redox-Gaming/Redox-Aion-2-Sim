"""Save what the simulator prints for every rotation with every character it fits, or compare two such folders.

    python tools/golden.py save FOLDER [--exe EXE]     run it on the code as it is, then again after a change
    python tools/golden.py compare OLD NEW             prints what differs; exit code 1 if anything does

`save` builds the program first, unless --exe names another one, so that it never looks at an old one. It also runs the
program examples/exact, which plays random characters and prints every result to the last digit.
"""
import argparse, concurrent.futures, difflib, json, os, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
MODES = {
    'plain': '-t 60 -n 200 --details',
    'long': '-t 180 -n 100 --vary 20 --end-hp 0 --details',
    'luck': '-t 60 -n 100 --luck --from-hit --details',
    'dummy': '-t 60 -n 100 --dummy --details',
}
# Programs in examples/, with a fixed seed.
EXAMPLES = {
    'exact': ['exact'],
}
MORE = ROOT / 'tools/golden_more.json'  # examples of your own: {"name": ["program", "argument", ...]}
if MORE.exists():
    EXAMPLES |= json.loads(MORE.read_text(encoding='utf-8'))
END = '.exe' if os.name == 'nt' else ''
CASTS = """0.0 delayed_explosion
0.6 element_enhancement
1.5 hellfire
1.9 firestorm   # a comment
2.2 winters_shackles
2.5 bittercold_wind
2.8 blaze
3.0 wish
3.4 flame_arrow
3.6 cold_storm
4.0 burst
4.2 fire_wall
4.6 pyroclasm
5.0 ice_chain
5.4 cold_wave
6.8 hellfire
7.4 frost
7.8 hellfire
"""


def run(exe, args):
    p = subprocess.run([exe, *args], capture_output=True, cwd=ROOT, timeout=300)
    text = lambda b: b.decode('utf-8').replace('\r\n', '\n')
    return f'exit {p.returncode}\n{text(p.stdout)}--- stderr\n{text(p.stderr)}'


def save(exe, out):
    out.mkdir(parents=True)
    (out / 'casts.in').write_text(CASTS, encoding='utf-8', newline='\n')
    files = lambda pattern: sorted(p.relative_to(ROOT).as_posix() for p in ROOT.glob(pattern))
    chars, rots = files('characters/*.toml'), files('rotations/**/*.txt')
    # Files that do not name a class are a Sorcerer's.
    of = lambda f: (re.search(r'^class\s*[=:]\s*"?(\w+)', (ROOT / f).read_text(encoding='utf-8'), re.M) or [0, 'sorcerer'])[1]
    classes = sorted({of(c) for c in chars})
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        pairs = [(c, r) for c in chars for r in rots if of(c) == of(r)]
        tries = pool.map(lambda x: run(exe, ['run', '-c', x[0], '-r', x[1], '-t', '1', '-n', '1']), pairs)
        pairs = [x for x, o in zip(pairs, tries) if 'does not have that stigma' not in o and 'Missing: ' not in o and 'none of these rotations is for' not in o]
        # Unusual specialisations, and a build that keeps running out of MP.
        odd = [(f'tests/fixtures/{x}.toml', f'tests/fixtures/{x}.txt') for x in ('rare', 'starved')]
        jobs = {}
        for c, r in pairs + odd:
            name = f'{pathlib.Path(c).stem}__{pathlib.Path(r).stem}__'
            for mode, options in MODES.items():
                jobs[name + mode] = ['run', '-c', c, '-r', r, *options.split()]
            jobs[name + 'timeline'] = ['timeline', '-c', c, '-r', r]
        for c in chars + [c for c, _ in odd]:
            all_ = [x for d, r in pairs + odd if d == c for x in ('-r', r)]
            jobs[f'{pathlib.Path(c).stem}__together'] = ['run', '-c', c, *all_, '-n', '100', '--vary', '20']
            if of(c) == 'sorcerer':
                jobs[f'{pathlib.Path(c).stem}__replay'] = ['replay', out / 'casts.in', '-c', c, '-t', '20', '-n', '50', '--dummy']
        for k in classes:
            mine = [c for c in chars if of(c) == k]
            both = [x for r in rots if all((c, r) in pairs for c in mine) for x in ('-r', r)]
            jobs['everyone' + ('' if k == 'sorcerer' else f'_{k}')] = ['run', *[x for c in mine for x in ('-c', c)], *both, '-n', '50']
        examples = pathlib.Path(exe).resolve().parent / 'examples'
        for name, (program, *args) in EXAMPLES.items():
            text = run(examples / f'{program}{END}', args)
            assert text.startswith('exit 0'), f'{name}: {text[-2000:]}'
            (out / f'{name}.txt').write_text(text, encoding='utf-8', newline='\n')
        for name, text in zip(jobs, pool.map(lambda a: run(exe, a), jobs.values())):
            (out / f'{name}.txt').write_text(text, encoding='utf-8', newline='\n')
    print(f'{len(pairs + odd)} pairs, {len(jobs) + len(EXAMPLES)} runs saved to {out}')


def compare(old, new):
    read = lambda d: {p.name: p.read_text(encoding='utf-8').splitlines() for p in d.glob('*.txt')}
    a, b = read(old), read(new)
    assert a and b, 'nothing saved there'
    bad = [n for n in sorted(a.keys() | b.keys()) if a.get(n) != b.get(n)]
    for n in bad:
        x, y = a.get(n, []), b.get(n, [])
        if len(x) > 5000:
            # Comparing that many lines properly takes minutes.
            rows = [(i, p, q) for i, (p, q) in enumerate(zip(x, y), 1) if p != q]
            print(f'{n}: {len(rows)} of {len(x)} lines differ, {len(y)} lines now')
            print('\n'.join(f'  line {i}\n  -{p}\n  +{q}' for i, p, q in rows[:20]))
            continue
        print('\n'.join(difflib.unified_diff(x, y, f'{old.name}/{n}', f'{new.name}/{n}', lineterm='', n=0)))
    print(f'{len(bad)} of {len(a.keys() | b.keys())} differ')
    return bool(bad)


if __name__ == '__main__':
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('what', choices=['save', 'compare'])
    ap.add_argument('folders', nargs='+', type=pathlib.Path)
    ap.add_argument('--exe')
    a = ap.parse_args()
    if a.what == 'save' and not a.exe:
        # --examples alone leaves the main program as it was.
        subprocess.run(['cargo', 'build', '--release', '--locked', '--bins', '--examples'], cwd=ROOT, check=True)
        a.exe = ROOT / f'target/release/aion2-sim{END}'
    a.exe = a.exe and pathlib.Path(a.exe).resolve()
    sys.stdout.reconfigure(encoding='utf-8')
    sys.exit(save(a.exe, a.folders[0]) if a.what == 'save' else compare(*a.folders))
