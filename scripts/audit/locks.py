#!/usr/bin/env python3
"""Reads the Rust sources for locks and cells that may be taken twice.

    python3 -I scripts/audit/locks.py  # a lock taken again on its own way
    python3 -I scripts/audit/locks.py waits    # waits, page and window calls under a lock
    python3 -I scripts/audit/locks.py again <folder of another checkout>

Run it by hand when a mend touches locks (KD-475). It is NOT a gate: it
knows no types, so a method and a function of one name are one to it, and
right code gives over a hundred lines. Compare its answer before and after
a mend and read what is new. It names KD-475's hang on d3416193
(island/look.rs, `by > glass::scene > glass::with` via with_icons).

It doesn't see through callbacks kept in a struct, trait objects, Drop
code, or what Windows and Tauri do inside a call: a line that is missing
proves nothing.
"""
import collections
import glob
import os
import re
import sys

mode = sys.argv[1] if len(sys.argv) > 1 else "again"
root = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
files=[f for f in glob.glob(root+'/**/*.rs',recursive=True) if '/target/' not in f and '/node_modules/' not in f]
def blank(s):
    # blank comments, strings, keep offsets
    out=list(s);i=0;n=len(s)
    while i<n:
        if s.startswith('//',i):
            j=s.find('\n',i); j=n if j<0 else j
            for k in range(i,j): out[k]=' '
            i=j
        elif s.startswith('/*',i):
            j=s.find('*/',i)+2
            for k in range(i,j):
                if out[k]!='\n': out[k]=' '
            i=j
        elif s[i]=='"' :
            r=re.search(r'r(#*)$',s[max(0,i-6):i])
            if r:
                e='"'+r.group(1); j=s.find(e,i+1)+len(e)
            else:
                j=i+1
                while j<n and s[j]!='"': j+= 2 if s[j]=='\\' else 1
                j+=1
            for k in range(i+1,min(j-1,n)):
                if out[k]!='\n': out[k]='_'
            i=j
        elif s[i]=="'" and re.match(r"'(\\.[^']*|[^\\'])'",s[i:i+12]):
            m=re.match(r"'(\\.[^']*|[^\\'])'",s[i:i+12]); 
            for k in range(i+1,i+m.end()-1): out[k]='_'
            i+=m.end()
        else: i+=1
    return ''.join(out)
O='([{';C=')]}'
def end_block(t,i):
    d=0
    while i<len(t):
        if t[i] in O:d+=1
        elif t[i] in C:
            d-=1
            if d<0:return i
        i+=1
    return i
def stmt_start(t,i):
    d=0;i-=1
    while i>=0:
        if t[i] in C:d+=1
        elif t[i] in O:
            d-=1
            if d<0:return i+1
        elif t[i]==';' and d==0:return i+1
        elif t[i]=='}' and d==0:return i+1
        i-=1
    return 0
def stmt_end(t,i):
    d=0
    while i<len(t):
        if t[i] in O:d+=1
        elif t[i] in C:
            d-=1
            if d<0:return i
        elif t[i]==';' and d==0:return i
        i+=1
    return i
F={}
for f in files:
    rel=f[len(root)+1:]
    if '/src/' not in rel or '/tests/' in rel or 'build.rs' in rel or rel.endswith('tests.rs'): continue
    t=blank(open(f).read())
    ti=[m.start() for m in re.finditer(r'#\[cfg\((all\()?test',t) if re.search(r'mod \w*tests?\b',t[m.start():m.start()+140])]
    F[rel]=t[:ti[-1]] if ti else t
# blank code that runs on another thread
def off(t):
    for m in re.finditer(r'\b(spawn|spawn_blocking|Builder::new\(\)[^;]*?\.spawn)\(',t):
        i=m.end();e=end_block(t,i)
        t=t[:i]+re.sub(r'[^\n]',' ',t[i:e])+t[e:]
    return t
F={k:off(v) for k,v in F.items()}
def mod(rel):
    p=rel[:-3].split('/src/')
    c={'src-tauri':'crate_app','crates/core':'kaleo_core','crates/taskbar-guard':'taskbar_guard','crates/watchdog':'watchdog'}.get(p[0],p[0])
    q=[x for x in p[1].split('/') if x not in('mod','lib','main')]
    return c,q
M=collections.defaultdict(list)
for r in F:
    c,q=mod(r)
    for n in range(len(q)+1): 
        if q: M[tuple(q[-n:]) if n else ()].append(r)
fn={}
for r,t in F.items():
    for m in re.finditer(r'\bfn (\w+)\b[^;{]*\{',t):
        e=end_block(t,m.end()); fn.setdefault((r,m.group(1)),[]).append((m.end(),e))
byname=collections.defaultdict(set)
for (r,n) in fn: byname[n].add(r)
use={}
for r,t in F.items():
    d={}
    for m in re.finditer(r'\buse ([^;]+);',t):
        def ex(p,s):
            s=s.strip()
            g=re.match(r'^([\w:]*?)(?:::)?\{(.*)\}$',s,re.S)
            if g:
                pre=p+[x for x in g.group(1).split('::') if x]; dep=0;cur='';
                for ch in g.group(2)+',':
                    if ch==',' and dep==0:
                        if cur.strip(): ex(pre,cur)
                        cur=''
                    else:
                        dep+= (ch=='{')-(ch=='}');cur+=ch
            else:
                a=s.split(' as ');full=p+a[0].strip().split('::')
                if full[-1]=='self': full=full[:-1]
                if full: d[(a[1] if len(a)>1 else full[-1]).strip()]=full
        ex([],m.group(1))
    use[r]=d
STD=set('get set insert remove push pop len clear take replace new from into as_ref as_mut iter next clone drop lock with send recv ok err map read write show hide open close start stop update run ask tell load store find filter now is_some is_none position view join place set_size set_position is_visible hwnd scale add key name id with_state default state look'.split())
def res(r,call,dot):
    parts=call.split('::');n=parts[-1]
    if dot:
        if (r,n) in fn: return [(r,n)]
        if n in STD: return []
        rs=byname.get(n,())
        return [(x,n) for x in rs] if len(rs)<=1 else []
    if len(parts)==1:
        if (r,n) in fn: return [(r,n)]
        u=use[r].get(n)
        if u: parts=u
        else: return []
    if parts[0] in use[r] and parts[0] not in('crate','super','self'): parts=use[r][parts[0]]+parts[1:]
    seg=[p for p in parts[:-1] if p not in('crate','super','self','kaleo_core','taskbar_guard')]
    ty=[p for p in seg if p[:1].isupper()]; seg=[p for p in seg if not p[:1].isupper()]
    if parts[0]=='Self' or (not seg and (r,n) in fn): return [(r,n)] if (r,n) in fn else []
    c=[x for x in M.get(tuple(seg),[]) if (x,n) in fn]
    if not c and seg: c=[x for x in M.get(tuple(seg[-1:]),[]) if (x,n) in fn]
    if not c: 
        # re-exported from a folder's mod
        c=[x for x in F if (x,n) in fn and seg and seg[-1] in x.split('/') ][:3]
    return [(x,n) for x in c]
CR=re.compile(r'(\.)?((?:\w+::)*\w+)(?:::<[^>()]*>)?\(')
def calls(r,a,e):
    out=[]
    for m in CR.finditer(F[r],a,e):
        if F[r][max(0,m.start()-3):m.start()]=='fn ': continue
        for x in res(r,m.group(2),bool(m.group(1))): out.append((x,m.start()))
    # functions handed by name
    return out
G={k:dict.fromkeys(x for a,e in v for x,_ in calls(k[0],a,e)) for k,v in fn.items()}
LK=re.compile(r'\b([A-Z][A-Z_0-9]{2,})(?:\.(?:0|1))?\s*(?:\.get\(\)\?\s*)?\.(lock|with_borrow_mut|with_borrow|with|try_lock)\(')
takes=collections.defaultdict(set)   # fn -> {(file,STATIC)}
for k,v in fn.items():
    for a,e in v:
        for m in LK.finditer(F[k[0]],a,e): takes[k].add((k[0],m.group(1)))
def line(r,i): return F[r].count('\n',0,i)+1
def bfs(starts,goal,ex=()):
    par={};q=collections.deque()
    for s in starts:
        if s not in par: par[s]=None;q.append(s)
    hit=[]
    while q:
        x=q.popleft()
        if goal in takes[x]: hit.append(x);continue
        for y in G.get(x,()):
            if y not in par: par[y]=x;q.append(y)
    for h in hit:
        p=[h]
        while par[p[-1]]: p.append(par[p[-1]])
        yield list(reversed(p))
# helper fns that hand out a guard or run a closure under it
helpers={}
for k,v in fn.items():
    r=k[0]
    for a,e in v:
        sig=F[r][max(0,F[r].rfind('fn ',0,a)):a]
        if 'MutexGuard' in sig and '&self' not in sig or 'Option<Taken>' in sig:
            for s in takes[k]: helpers[k]=(s,'guard')
        elif re.search(r'impl (?:for<[^>]*> )?FnOnce',sig) and takes[k] and e-a<700:
            for s in takes[k]: helpers[k]=(s,'closure')
def region(r,start,after):
    t=F[r];a=stmt_start(t,start);head=t[a:start].strip();se=stmt_end(t,after);tail=re.sub(r'\s','',t[after:se])
    kept=re.match(r'^(\.unwrap_or_else\([\w:]*into_inner\)|\?|\.ok\(\)\?)*$',tail)
    m=re.match(r'let\s+(?:mut\s+)?(\w+)(\s*:[^=]*)?\s*=',head); g=re.match(r'let\s+(?:Ok|Some)\((?:mut\s+)?(\w+)\)',head)
    nm=None
    if g and 'else' in tail: nm=g.group(1)
    elif m and kept and not re.search(r'=\s*\*',head): nm=m.group(1)
    if nm:
        e=end_block(t,se+1); d=re.search(r'\bdrop\(\s*'+nm+r'\s*\)',t[se:e]); return after,(se+d.start() if d else e)
    if re.search(r'\b(if|while)\s+let\b|\bmatch\b',head):
        d=0;j=after
        while j<len(t):
            if t[j] in '([': d+=1
            elif t[j] in ')]': d-=1
            elif t[j]=='{' and d<=0: break
            j+=1
        return after,end_block(t,j+1)
    return after,se

# helpers of helpers: a closure handed in is run inside another helper's closure or under a guard
def param(r,a):
    sig=F[r][max(0,F[r].rfind('fn ',0,a)):a]
    m=re.search(r'(\w+)\s*:\s*(?:&(?:mut )?|Box<)?\s*(?:impl|dyn)\s+(?:for<[^>]*>\s*)?Fn(?:Once|Mut)?\b',sig) or None
    if m: return m.group(1)
    g=re.search(r'\b([A-Z]\w*)\s*:\s*(?:for<[^>]*>\s*)?Fn(?:Once|Mut)?\b',sig)
    if g:
        m=re.search(r'(\w+)\s*:\s*'+g.group(1)+r'\b',sig[sig.find('('):]); return m.group(1) if m else None
multi=collections.defaultdict(set)
for k,(g,kind) in helpers.items(): multi[k].add((g,kind))
for _ in range(6):
    n=sum(map(len,multi.values()))
    for k,v in fn.items():
        r=k[0]
        for a,e in v:
            p=param(r,a)
            if not p: continue
            regs=[]
            for m in LK.finditer(F[r],a,e):
                if m.group(2)=='try_lock': continue
                regs.append(((r,m.group(1)),region(r,m.start(),end_block(F[r],m.end())+1) if m.group(2)=='lock' else (m.end(),end_block(F[r],m.end()))))
            for m in CR.finditer(F[r],a,e):
                for q2 in res(r,m.group(2),bool(m.group(1))):
                    for g,kind in list(multi.get(q2,())):
                        regs.append((g,(m.end(),end_block(F[r],m.end())) if kind=='closure' else region(r,m.start(),end_block(F[r],m.end())+1)))
            for g,(i,j) in regs:
                if re.search(r'\b'+p+r'\b',F[r][i:j]): multi[k].add((g,'closure'))
    if sum(map(len,multi.values()))==n: break

if mode == 'again':
    seen=set()
    def report(r,i,j,goal,why):
        st=[x for x,_ in calls(r,i,j)]
        for p in bfs(st,goal):
            key=(r,line(r,i),goal,p[-1])
            if key in seen: continue
            seen.add(key)
            print(f"{r}:{line(r,i)}-{line(r,j)} {goal[1]}({goal[0].split('/')[-1]}) {why}: "+' > '.join(x[0].split('/src/')[-1]+'::'+x[1] for x in p))
    for r,t in F.items():
        for m in LK.finditer(t):
            g=(r,m.group(1))
            if m.group(2)=='try_lock': continue
            if m.group(2) in('lock',): i,j=region(r,m.start(),end_block(t,m.end())+1)
            else: i,j=m.end(),end_block(t,m.end())
            report(r,i,j,g,m.group(2))
        for m in CR.finditer(t):
            if t[max(0,m.start()-3):m.start()]=='fn ' : continue
            for k in res(r,m.group(2),bool(m.group(1))):
                for g,kind in multi.get(k,()):
                    if kind=='closure': i,j=m.end(),end_block(t,m.end())
                    else: i,j=region(r,m.start(),end_block(t,m.end())+1)
                    report(r,i,j,g,'via '+k[1])

else:
    for k in list(G):
        if k[0].endswith('settings_write.rs'): G[k]={}
    P={'getter':r'\.(hwnd|inner_size|outer_size|inner_position|outer_position|scale_factor|is_visible|is_focused|is_minimized|is_maximized|current_monitor|primary_monitor|available_monitors|cursor_position|title|url|theme)\(\)',
     'emit':r'\.emit(_to)?\(|\.eval\(',
     'wait':r'\.recv\(\)|\.recv_timeout\(|\.join\(\)(?!\w)|WaitFor\w+\(|\.wait\w*\(|block_on\(',
     'pump':r'\b(SendMessage\w*|SetWindowPos|ShowWindow|DestroyWindow|CreateWindowExW|SetForegroundWindow|SetWindowTextW|SetFocus|SetWindowLong\w*|DeferWindowPos|RegisterDragDrop|RevokeDragDrop|DoDragDrop|CoCreateInstance|ShellExecute\w*|SHGetFileInfo\w*)\('}
    P={k:re.compile(v) for k,v in P.items()}
    has={n:{k for k,v in fn.items() if any(p.search(F[k[0]],a,e) for a,e in v)} for n,p in P.items()}
    mut={(r,m.group(1)) for r,t in F.items() for m in re.finditer(r'static ([A-Z_0-9]+)\s*:[^=;]*Mutex',t)}
    out=collections.OrderedDict()
    def go(r,i,j,g):
        if g not in mut: return
        for n,p in P.items():
            m=p.search(F[r],i,j)
            if m: out.setdefault((g,n),[]).append(f"{r.split('/src/')[-1]}:{line(r,i)} direct {m.group(0)}")
            par={x:None for x,_ in calls(r,i,j)};q=collections.deque(par)
            while q:
                x=q.popleft()
                if x in has[n]:
                    pa=[x]
                    while par[pa[-1]]: pa.append(par[pa[-1]])
                    out.setdefault((g,n),[]).append(f"{r.split('/src/')[-1]}:{line(r,i)} "+' > '.join(a[0].split('/src/')[-1][:-3]+'::'+a[1] for a in reversed(pa)));break
                for y in G.get(x,()):
                    if y not in par: par[y]=x;q.append(y)
    for r,t in F.items():
        for m in LK.finditer(t):
            if m.group(2)=='lock':
                i,j=region(r,m.start(),end_block(t,m.end())+1);go(r,i,j,(r,m.group(1)))
        for m in CR.finditer(t):
            if t[max(0,m.start()-3):m.start()]=='fn ':continue
            for k in res(r,m.group(2),bool(m.group(1))):
                for g,kind in multi.get(k,()):
                    i,j=(m.end(),end_block(t,m.end())) if kind=='closure' else region(r,m.start(),end_block(t,m.end())+1)
                    go(r,i,j,g)
    for (g,n),v in out.items(): 
        for x in dict.fromkeys(v): print(n,g[0].split('/src/')[-1][:-3]+'.'+g[1],'|',x)
