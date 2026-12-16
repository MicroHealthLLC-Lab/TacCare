#!/bin/sh
# Every command the Rust side defines is registered, and every command the screens call exists.
cd "$(dirname "$0")/.." && python3 - <<'P'
import re,glob,sys
s=open('src-tauri/src/lib.rs').read()+open('src-tauri/src/link.rs').read(); reg=s[s.index('generate_handler!'):]; reg=set(re.findall(r'\w+',reg[:reg.index(']')]))
made=set(re.findall(r'#\[tauri::command\]\s*(?:pub )?(?:async )?fn (\w+)',s)); used=set()
for f in glob.glob('ui/src/*.rs'): used|=set(re.findall(r'(?:call(?:::<[^(]*>)?|\.send)\("(\w+)"',open(f).read()))
used|=set(re.findall(r'core\.invoke\("(\w+)"',open('ui/native.js').read()))
bad=[f'{c} is not registered' for c in made-reg]+[f'{c} is called but does not exist' for c in used-made]
print('\n'.join(bad) or f'{len(made)} commands registered, {len(used)} in use'); sys.exit(bool(bad))
P
