"""The licence texts of every library inside the program, for the package."""
import glob, json, os, re, subprocess, sys
meta = json.loads(subprocess.check_output(sys.argv[1].split() + ['metadata', '--locked', '--format-version', '1', '--filter-platform', 'x86_64-unknown-linux-musl']))
used = {n['id'] for n in meta['resolve']['nodes']}
print('Window Shelf contains these libraries. cosmic-protocols is under the GNU GPL version 3 only, so the program as a whole is under that version.\n')
for p in sorted(meta['packages'], key=lambda p: p['name']):
    if p['id'] not in used or not p['source']: continue
    folder = os.path.dirname(p['manifest_path'])
    files = sorted(f for f in glob.glob(folder + '/*') if re.match(r'(licen[cs]e|copying|copyright|notice)', os.path.basename(f), re.I) and os.path.isfile(f))
    # Where there is a choice, MIT is the one taken.
    files = [f for f in files if 'mit' in f.lower().rsplit('/', 1)[1]] or files
    print(f"=== {p['name']} {p['version']} ({p['license']}) {p['repository'] or ''}\nAuthors: {', '.join(p['authors']) or 'see its site'}\n")
    for f in files: print(open(f, encoding='utf8', errors='replace').read().strip(), '\n')
    seen = set()
    for f in sorted(glob.glob(folder + '/**/*.xml', recursive=True)):
        for text in re.findall(r'<copyright>(.*?)</copyright>', open(f, encoding='utf8', errors='replace').read(), re.S):
            text = '\n'.join(l.strip() for l in text.strip().splitlines())
            if text not in seen: seen.add(text); print(text, '\n')
