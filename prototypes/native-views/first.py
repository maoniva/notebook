import re,sys,glob,collections,statistics as st
d=collections.defaultdict(list)
for f in sorted(glob.glob(sys.argv[1]+'/'+sys.argv[2]+'-*.log')):
    how=f.split('/')[-1].split('-')[1]; g=None
    for l in open(f):
        if ' down ' in l: g={'s':l.split('down ')[1].split()[0]}
        elif g is not None:
            m=re.search(r'began UIScrollViewPan.*travel=(\S+) after_down_ms=(\S+)',l)
            if m: g.setdefault('p',(float(m[2]),float(m[1])))
            m=re.search(r'offset HostScrollView .*after_down_ms=(\S+) travel=(\S+)',l)
            if m: g.setdefault('o',(float(m[1]),float(m[2])))
            if ' lift ' in l: d[g['s'],how].append(g); g=None
for k,v in sorted(d.items()):
    for w in 'po':
        x=[g[w] for g in v if w in g]; print(*k,w,len(x),'mean',round(st.mean(a[0] for a in x),1),sorted(round(a[0]) for a in x),'travel',sorted(round(a[1]) for a in x))
